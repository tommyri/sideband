//! Minimal Annex-B inspection used to place Sideband group boundaries, and the
//! picture order our encoders leave unsaid.

use bytes::Bytes;
use kodecs_h264::{PicOrderCnt, Restriction, Sps, Vui};

/// Declare that pictures arrive in display order. Sideband never encodes
/// B-frames, but some encoders don't say so. A decoder then holds back several
/// pictures, and loses them when the next group resets it.
pub(crate) fn in_decode_order(access_unit: &Bytes) -> Bytes {
    let starts: Vec<_> = StartCodes {
        bytes: access_unit,
        offset: 0,
    }
    .collect();
    let mut out = Vec::new();
    for (index, &start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(access_unit.len());
        let unit = &access_unit[start..end];
        let written = out.len();
        if !declare_order(&unit[start_code_len(unit)..], &mut out) {
            out.truncate(written);
            out.extend_from_slice(unit);
        }
    }
    if out.is_empty() {
        access_unit.clone()
    } else {
        out.into()
    }
}

/// Append the corrected parameter set. False leaves the original in place.
fn declare_order(nal: &[u8], out: &mut Vec<u8>) -> bool {
    if nal.first().is_none_or(|header| header & 0x1f != 7) {
        return false;
    }
    let Ok(mut sps) = Sps::parse(nal, nal.len()) else {
        return false;
    };
    if sps.pic_order_cnt == PicOrderCnt::Decode {
        return false;
    }
    let vui = sps.vui.get_or_insert(Vui {
        aspect_ratio: None,
        overscan_appropriate: None,
        video_signal: None,
        chroma_loc: None,
        timing: None,
        nal_hrd: None,
        vcl_hrd: None,
        low_delay_hrd: false,
        pic_struct_present: false,
        restriction: None,
    });
    // The other values are the ones H.264 implies when they are absent (E.2.1).
    vui.restriction
        .get_or_insert(Restriction {
            motion_vectors_over_pic_boundaries: true,
            max_bytes_per_pic_denom: 2,
            max_bits_per_mb_denom: 1,
            log2_max_mv_length_horizontal: 15,
            log2_max_mv_length_vertical: 15,
            max_num_reorder_frames: 0,
            max_dec_frame_buffering: sps.max_num_ref_frames,
        })
        .max_num_reorder_frames = 0;
    sps.write(nal[0] >> 5 & 3, out).is_ok()
}

/// Whether an Annex-B access unit contains an H.264 IDR slice.
#[cfg(feature = "capture")]
pub(crate) fn is_idr(bytes: &[u8]) -> bool {
    nal_units(bytes).any(|nal| nal.first().is_some_and(|header| header & 0x1f == 5))
}

#[cfg(feature = "capture")]
fn nal_units(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    StartCodes { bytes, offset: 0 }.filter_map(|start| {
        let payload = start + start_code_len(&bytes[start..]);
        let end = find_start(bytes, payload).unwrap_or(bytes.len());
        (payload < end).then_some(&bytes[payload..end])
    })
}

struct StartCodes<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl Iterator for StartCodes<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        let start = find_start(self.bytes, self.offset)?;
        self.offset = start + start_code_len(&self.bytes[start..]);
        Some(start)
    }
}

fn find_start(bytes: &[u8], from: usize) -> Option<usize> {
    (from..bytes.len().saturating_sub(2)).find(|&index| {
        bytes[index] == 0
            && bytes[index + 1] == 0
            && (bytes[index + 2] == 1
                || (bytes.get(index + 2) == Some(&0) && bytes.get(index + 3) == Some(&1)))
    })
}

fn start_code_len(bytes: &[u8]) -> usize {
    if bytes.get(2) == Some(&1) { 3 } else { 4 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "capture")]
    #[test]
    fn finds_idr_after_parameter_sets() {
        let access_unit = [
            0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 4, 5,
        ];
        assert!(is_idr(&access_unit));
        assert!(!is_idr(&[0, 0, 1, 0x41, 1, 2]));
        assert!(!is_idr(&[]));
    }

    #[test]
    fn declares_picture_order_and_changes_nothing_else() {
        use kodecs_h264::{Level, Profile, SpsBuilder};
        let build = |order| {
            SpsBuilder::new(Profile::High, Level::new(42))
                .resolution(1920, 1080)
                .pic_order_cnt(order)
                .max_num_ref_frames(2)
                .build()
                .unwrap()
        };
        let unit = |sps: &Sps| {
            let mut bytes = Vec::new();
            sps.write(3, &mut bytes).unwrap();
            bytes.extend([0, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 4, 5]);
            Bytes::from(bytes)
        };
        let mut expected = build(PicOrderCnt::Lsb { log2_max_lsb: 4 });
        let silent = unit(&expected);
        let fixed = in_decode_order(&silent);
        assert!(fixed.ends_with(&[0, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 4, 5]));
        let starts = |bytes: &Bytes| StartCodes { bytes, offset: 0 }.collect::<Vec<_>>();
        let sps = Sps::parse(&fixed[4..starts(&fixed)[1]], 1024).unwrap();
        let restriction = sps.vui.as_ref().unwrap().restriction.unwrap();
        assert_eq!(restriction.max_num_reorder_frames, 0);
        assert_eq!(restriction.max_dec_frame_buffering, 2);
        expected.vui.clone_from(&sps.vui);
        assert_eq!(sps, expected);
        assert_eq!(in_decode_order(&fixed), fixed);

        // Nothing to add, or nothing that can be read.
        let ordered = unit(&build(PicOrderCnt::Decode));
        assert_eq!(in_decode_order(&ordered), ordered);
        for other in [
            &[][..],
            &[1, 2, 3],
            &[0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x65, 4],
        ] {
            assert_eq!(in_decode_order(&Bytes::copy_from_slice(other)), other);
        }
    }
}
