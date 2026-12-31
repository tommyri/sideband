// The version in crates/ss-server/Cargo.toml.
export const readVersion = (cargo) => cargo.match(/^version = "([^"]+)"/m)[1]
