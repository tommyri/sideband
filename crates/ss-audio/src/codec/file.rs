use super::{Error, native};

/// 120 ms, the longest packet that Opus has.
const LONGEST: usize = 5760;
/// The most that such a packet can hold, 48 frames of 1275 bytes with room
/// for their lengths.
const MAX_BYTES: usize = 64 * 1024;

/// Decodes the packets of an Opus file, whatever their duration.
pub struct FileDecoder {
    inner: native::Decoder,
    pcm: Box<[f32]>,
}

impl FileDecoder {
    /// Construct for any mono or stereo file. It always answers in stereo.
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            inner: native::Decoder::new(2)?,
            pcm: vec![0.0; LONGEST * 2].into_boxed_slice(),
        })
    }

    /// Decode the next packet to interleaved stereo.
    pub fn decode(&mut self, packet: &[u8]) -> Result<&[f32], Error> {
        let samples = self
            .inner
            .decode_up_to(MAX_BYTES, Some(packet), false, &mut self.pcm)?;
        Ok(&self.pcm[..samples * 2])
    }
}
