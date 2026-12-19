//! Admission gate for Open servers. Verifiers never leave the server.
use std::time::Duration;

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

use super::{Error, db, settings};

// Bound memory across the admin endpoint and all incoming connections. Acquire
// before spawning and hold the permit until the blocking job actually exits.
static HASH_JOBS: Semaphore = Semaphore::const_new(2);

pub(crate) fn valid(password: &str) -> bool {
    password.len() <= 256 && !password.trim().is_empty()
}

async fn run<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let permit = HASH_JOBS.try_acquire().map_err(|_| Error::RateLimited {
        retry_after: Duration::from_secs(1),
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job()
    })
    .await
    .map_err(|_| Error::PasswordService)?
}

pub(crate) async fn hash(password: Zeroizing<String>) -> Result<String, Error> {
    run(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|_| Error::PasswordService)
    })
    .await
}

/// A password verified against this exact policy. Recheck at the point of use
/// so changing the setting during an expensive verification cannot grant access.
pub(super) struct Admission(Option<String>);

impl Admission {
    pub(super) async fn verify(pool: &db::Pool, password: &str) -> Result<Self, Error> {
        let stored = {
            let mut conn = pool.read().await?;
            settings::get(&mut conn, settings::SERVER_PASSWORD).await?
        };
        let Some(stored) = stored else {
            return if password.is_empty() {
                Ok(Self(None))
            } else {
                Err(Error::ConflictPolicy)
            };
        };
        if password.is_empty() {
            return Err(Error::ServerPasswordRequired);
        }
        if !valid(password) {
            return Err(Error::ServerPasswordInvalid);
        }
        let password = Zeroizing::new(password.to_owned());
        run(move || {
            let parsed = PasswordHash::new(&stored.value).map_err(|_| Error::PasswordService)?;
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .map_err(|_| Error::ServerPasswordInvalid)?;
            Ok(Self(Some(stored.value)))
        })
        .await
    }

    pub(super) async fn recheck(&self, conn: &mut sqlx::SqliteConnection) -> Result<(), Error> {
        let current = settings::get(conn, settings::SERVER_PASSWORD).await?;
        if current.map(|setting| setting.value) == self.0 {
            Ok(())
        } else {
            Err(Error::ConflictPolicy)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn enabling_or_rotating_during_verification_invalidates_admission() {
        let pool = db::testing::pool().await;
        let unprotected = Admission::verify(&pool, "").await.unwrap();
        let first = hash(Zeroizing::new("initial".into())).await.unwrap();
        assert!(first.starts_with("$argon2id$"));
        {
            let mut conn = pool.write().await;
            settings::set(&mut conn, settings::SERVER_PASSWORD, &first)
                .await
                .unwrap();
            assert!(matches!(
                unprotected.recheck(&mut conn).await,
                Err(Error::ConflictPolicy)
            ));
        }
        let admitted = Admission::verify(&pool, "initial").await.unwrap();
        let next = hash(Zeroizing::new("replacement".into())).await.unwrap();
        let mut conn = pool.write().await;
        settings::set(&mut conn, settings::SERVER_PASSWORD, &next)
            .await
            .unwrap();
        assert!(matches!(
            admitted.recheck(&mut conn).await,
            Err(Error::ConflictPolicy)
        ));
    }
}
