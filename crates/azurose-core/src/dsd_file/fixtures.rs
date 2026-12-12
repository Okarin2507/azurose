//! Synthetic DSD files for tests (here and in the scanner).

pub fn id3_tag(title: &str, artist: &str, album: Option<&str>) -> Vec<u8> {
    id3_tag_with_cover(title, artist, album, None)
}

/// [`id3_tag`] plus an `APIC` front cover holding `png`.
pub fn id3_tag_with_cover(
    title: &str,
    artist: &str,
    album: Option<&str>,
    png: Option<&[u8]>,
) -> Vec<u8> {
    let mut frames = Vec::new();
    let mut frame = |id: &[u8; 4], body: &[u8]| {
        frames.extend_from_slice(id);
        frames.extend_from_slice(&synchsafe(body.len() as u32));
        frames.extend_from_slice(&[0, 0]); // flags
        frames.extend_from_slice(body);
    };
    let text = |t: &str| [&[3u8][..], t.as_bytes()].concat(); // UTF-8
    frame(b"TIT2", &text(title));
    frame(b"TPE1", &text(artist));
    if let Some(album) = album {
        frame(b"TALB", &text(album));
    }
    if let Some(png) = png {
        // Latin-1, MIME type, front cover, empty description, data.
        frame(b"APIC", &[&b"\x00image/png\x00\x03\x00"[..], png].concat());
    }
    let mut tag = b"ID3\x04\x00\x00".to_vec();
    tag.extend_from_slice(&synchsafe(frames.len() as u32));
    tag.extend_from_slice(&frames);
    tag
}

fn synchsafe(n: u32) -> [u8; 4] {
    [
        (n >> 21) as u8 & 0x7f,
        (n >> 14) as u8 & 0x7f,
        (n >> 7) as u8 & 0x7f,
        n as u8 & 0x7f,
    ]
}

/// A DSF file: `channels` x `groups` blocks of `block` bytes, `samples` per channel, LSB-first.
pub fn dsf(
    rate: u32,
    channels: u32,
    samples: u64,
    block: u32,
    groups: u64,
    id3: Option<&[u8]>,
) -> Vec<u8> {
    let data_bytes = groups * u64::from(block) * u64::from(channels);
    let data_chunk = 12 + data_bytes;
    let data_end = 28 + 52 + data_chunk;
    let total = data_end + id3.map_or(0, |t| t.len() as u64);
    let mut b = Vec::new();
    b.extend_from_slice(b"DSD ");
    b.extend_from_slice(&28u64.to_le_bytes());
    b.extend_from_slice(&total.to_le_bytes());
    b.extend_from_slice(&(if id3.is_some() { data_end } else { 0 }).to_le_bytes());
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&52u64.to_le_bytes());
    for v in [1u32, 0, 2, channels, rate, 1] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&samples.to_le_bytes());
    b.extend_from_slice(&block.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_chunk.to_le_bytes());
    b.extend((0..data_bytes).map(|i| i as u8));
    if let Some(t) = id3 {
        b.extend_from_slice(t);
    }
    b
}

fn dff_chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut c = id.to_vec();
    c.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    c.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        c.push(0);
    }
    c
}

fn diin_text(id: &[u8; 4], text: &str) -> Vec<u8> {
    let mut p = (text.len() as u32).to_be_bytes().to_vec();
    p.extend_from_slice(text.as_bytes());
    dff_chunk(id, &p)
}

/// A DSDIFF file with `data_bytes` of interleaved sound data.
pub fn dff(
    rate: u32,
    channels: u16,
    compression: &[u8; 4],
    data_bytes: usize,
    id3: Option<&[u8]>,
    diin: Option<(&str, &str)>,
) -> Vec<u8> {
    let mut prop = b"SND ".to_vec();
    prop.extend(dff_chunk(b"FS  ", &rate.to_be_bytes()));
    let mut chnl = channels.to_be_bytes().to_vec();
    for i in 0..channels {
        chnl.extend_from_slice(if i == 0 { b"SLFT" } else { b"SRGT" });
    }
    prop.extend(dff_chunk(b"CHNL", &chnl));
    let mut cmpr = compression.to_vec();
    cmpr.extend_from_slice(b"\x0eNot compressed\x00");
    prop.extend(dff_chunk(b"CMPR", &cmpr));
    prop.extend(dff_chunk(b"ABSS", &[0; 8]));

    let mut body = b"DSD ".to_vec();
    body.extend(dff_chunk(b"FVER", &0x0105_0000u32.to_be_bytes()));
    body.extend(dff_chunk(b"PROP", &prop));
    let sound: Vec<u8> = (0..data_bytes).map(|i| i as u8).collect();
    body.extend(dff_chunk(
        if compression == b"DST " {
            b"DST "
        } else {
            b"DSD "
        },
        &sound,
    ));
    if let Some((title, artist)) = diin {
        let mut d = diin_text(b"DIAR", artist);
        d.extend(diin_text(b"DITI", title));
        body.extend(dff_chunk(b"DIIN", &d));
    }
    if let Some(t) = id3 {
        body.extend(dff_chunk(b"ID3 ", t));
    }
    let mut b = b"FRM8".to_vec();
    b.extend_from_slice(&(body.len() as u64).to_be_bytes());
    b.extend(body);
    b
}
