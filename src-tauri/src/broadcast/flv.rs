//! Packs encoded pictures and sound the way RTMP servers expect them (FLV tag bodies).

/// AAC-LC, 48 kHz, stereo.
const AAC_CONFIG: [u8; 2] = [0x11, 0x90];
const AAC_TAG: u8 = 0xAF;
const NAL_IDR: u8 = 5;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;
const NAL_DELIMITER: u8 = 9;

/// The parameter sets a player needs before the first picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParameterSets {
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
}

impl ParameterSets {
    /// Finds both in an encoder's output or header; `None` when one is missing.
    pub fn find(annex_b: &[u8]) -> Option<Self> {
        let of_type = |wanted| nal_units(annex_b).find(|unit| nal_type(unit) == wanted).map(<[u8]>::to_vec);
        let sets = Self { sps: of_type(NAL_SPS)?, pps: of_type(NAL_PPS)? };
        (sets.sps.len() >= 4).then_some(sets)
    }

    /// The first video message of a stream.
    pub fn video_header(&self) -> Vec<u8> {
        let mut body = vec![0x17, 0, 0, 0, 0, 1, self.sps[1], self.sps[2], self.sps[3], 0xFF, 0xE1];
        body.extend((self.sps.len() as u16).to_be_bytes());
        body.extend(&self.sps);
        body.push(1);
        body.extend((self.pps.len() as u16).to_be_bytes());
        body.extend(&self.pps);
        body
    }
}

fn nal_type(unit: &[u8]) -> u8 {
    unit.first().map_or(0, |byte| byte & 0x1F)
}

/// Splits at start codes (00 00 01, with or without another leading zero).
fn nal_units(annex_b: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = after_start_code(annex_b);
    std::iter::from_fn(move || {
        let current = rest?;
        let end = find_start_code(current).unwrap_or(current.len());
        rest = after_start_code(&current[end..]);
        let unit = &current[..end];
        let trailing = unit.iter().rev().take_while(|&&byte| byte == 0).count();
        Some(&unit[..unit.len() - trailing])
    })
    .filter(|unit| !unit.is_empty())
}

fn find_start_code(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|bytes| bytes == [0, 0, 1])
}

fn after_start_code(data: &[u8]) -> Option<&[u8]> {
    find_start_code(data).map(|at| &data[at + 3..])
}

pub fn is_keyframe(annex_b: &[u8]) -> bool {
    nal_units(annex_b).any(|unit| nal_type(unit) == NAL_IDR)
}

/// One encoded picture. Parameter sets travel in the header instead.
pub fn video_body(annex_b: &[u8], is_key: bool) -> Vec<u8> {
    let mut body = Vec::with_capacity(annex_b.len() + 16);
    body.extend([if is_key { 0x17 } else { 0x27 }, 1, 0, 0, 0]);
    for unit in nal_units(annex_b).filter(|unit| !matches!(nal_type(unit), NAL_SPS | NAL_PPS | NAL_DELIMITER)) {
        body.extend((unit.len() as u32).to_be_bytes());
        body.extend(unit);
    }
    body
}

pub fn audio_header() -> Vec<u8> {
    vec![AAC_TAG, 0, AAC_CONFIG[0], AAC_CONFIG[1]]
}

pub fn audio_body(aac: &[u8]) -> Vec<u8> {
    let mut body = vec![AAC_TAG, 1];
    body.extend(aac);
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYFRAME: &[u8] = &[
        0, 0, 0, 1, 0x09, 0xF0, 0, 0, 0, 1, 0x67, 0x64, 0x00, 0x2A, 0xAC, 0, 0, 0, 1, 0x68, 0xEE, 0x3C, 0, 0, 1, 0x65,
        0x88, 0x84,
    ];

    #[test]
    fn finds_parameter_sets() {
        let sets = ParameterSets::find(KEYFRAME).unwrap();
        assert_eq!(sets.sps, [0x67, 0x64, 0x00, 0x2A, 0xAC]);
        assert_eq!(sets.pps, [0x68, 0xEE, 0x3C]);
        assert_eq!(&sets.video_header()[..11], [0x17, 0, 0, 0, 0, 1, 0x64, 0x00, 0x2A, 0xFF, 0xE1]);
        assert_eq!(ParameterSets::find(&KEYFRAME[..16]), None);
    }

    #[test]
    fn picture_keeps_only_its_slices() {
        assert!(is_keyframe(KEYFRAME));
        assert_eq!(video_body(KEYFRAME, true), [0x17, 1, 0, 0, 0, 0, 0, 0, 3, 0x65, 0x88, 0x84]);
        assert!(!is_keyframe(&[0, 0, 1, 0x41, 0x9A]));
    }
}
