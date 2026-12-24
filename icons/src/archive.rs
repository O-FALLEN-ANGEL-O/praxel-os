//! Opens zip and tar files. Nothing in them is trusted: every number is checked, a name is only ever a label,
//! and reading stops at a limit whatever the file says about its size.
use flate2::read::DeflateDecoder;
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

pub struct Entry {
    pub name: String,
    pub size: u64,
    /// What a link holds is the name of another file.
    pub link: bool,
    at: u64,
    packed: u64,
    deflated: bool,
}
pub struct Archive {
    file: File,
    zip: bool,
    pub entries: Vec<Entry>,
    /// Something inside needs a password.
    pub locked: bool,
}
const MOST: usize = 250_000;
const DIRECTORY: u64 = 64 << 20;

pub fn u16at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?))
}
pub fn u32at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))
}
fn u64at(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i.checked_add(8)?)?.try_into().ok()?))
}
fn wrong(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}
fn part(file: &File, at: u64, len: u64) -> io::Result<Vec<u8>> {
    let mut f = file;
    f.seek(SeekFrom::Start(at))?;
    let mut b = Vec::with_capacity(len.min(1 << 20) as usize);
    f.take(len).read_to_end(&mut b)?;
    Ok(b)
}

impl Archive {
    pub fn open(path: &Path) -> io::Result<Archive> {
        let file = File::open(path)?;
        let head = part(&file, 0, 512)?;
        let zip = head.starts_with(b"PK");
        let mut a = Archive { file, zip, entries: vec![], locked: false };
        if zip {
            a.directory()?;
        } else if head.get(257..262) == Some(b"ustar") {
            a.tar()?;
        } else {
            return Err(wrong("not an archive"));
        }
        Ok(a)
    }
    /// The list at the end of a zip file.
    fn directory(&mut self) -> io::Result<()> {
        let len = self.file.metadata()?.len();
        let from = len.saturating_sub(66_000);
        let tail = part(&self.file, from, 66_000)?;
        let end = (0..tail.len().saturating_sub(21))
            .rev()
            .find(|&i| {
                tail[i..].starts_with(b"PK\x05\x06")
                    && i + 22 + u16at(&tail, i + 20).unwrap_or(0) as usize <= tail.len()
            })
            .ok_or_else(|| wrong("the end of the file is missing"))?;
        let n = |i| u32at(&tail, end + i).unwrap_or(0) as u64;
        let (mut size, mut start, mut stop) = (n(12), n(16), from + end as u64);
        // Very long lists have a second, larger set of numbers just before this one.
        if let Some(i) = end.checked_sub(20).filter(|&i| tail[i..].starts_with(b"PK\x06\x07")) {
            let at = u64at(&tail, i + 8).unwrap_or(0);
            let b = part(&self.file, at, 56)?;
            if b.starts_with(b"PK\x06\x06") {
                (size, start, stop) = (u64at(&b, 40).unwrap_or(0), u64at(&b, 48).unwrap_or(0), at);
            }
        }
        if size > DIRECTORY || size > stop {
            return Err(wrong("the list of files is damaged"));
        }
        // Something may stand in front of the archive. Then every position is off by the same amount.
        let shift = (stop - size).saturating_sub(start);
        let b = part(&self.file, start + shift, size)?;
        let mut i = 0;
        while b.get(i..i + 4) == Some(b"PK\x01\x02") && self.entries.len() < MOST {
            let short = |k| u16at(&b, i + k).unwrap_or(0) as usize;
            let long = |k| u32at(&b, i + k).unwrap_or(0) as u64;
            let (names, extra, note) = (short(28), short(30), short(32));
            let (mut packed, mut size, mut at) = (long(20), long(24), long(42));
            let Some(name) = b.get(i + 46..i + 46 + names) else { break };
            let mut x = i + 46 + names;
            let last = (x + extra).min(b.len());
            while x + 4 <= last {
                let (id, l) = (u16at(&b, x).unwrap_or(0), u16at(&b, x + 2).unwrap_or(0) as usize);
                if id == 1 {
                    let mut k = x + 4;
                    for v in [&mut size, &mut packed, &mut at] {
                        if *v == u32::MAX as u64 {
                            *v = u64at(&b, k).unwrap_or(*v);
                            k += 8;
                        }
                    }
                }
                x += 4 + l;
            }
            let how = short(10);
            if short(8) & 1 == 1 {
                self.locked = true;
            } else if (how == 0 || how == 8) && size > 0 {
                let name = String::from_utf8_lossy(name).replace('\\', "/");
                let link = (long(38) >> 16) & 0xf000 == 0xa000;
                self.entries.push(Entry { name, size, link, at: at + shift, packed, deflated: how == 8 });
            }
            i += 46 + names + extra + note;
        }
        Ok(())
    }
    fn tar(&mut self) -> io::Result<()> {
        let (mut pos, mut long) = (0u64, None::<String>);
        let text = |b: &[u8]| String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or(b)).into_owned();
        while self.entries.len() < MOST {
            let h = part(&self.file, pos, 512)?;
            if h.len() < 512 || h[0] == 0 {
                break;
            }
            // Octal digits, or a plain number when the first bit is set.
            let size = if h[124] & 0x80 != 0 {
                h[128..136].iter().fold(0u64, |a, &c| a << 8 | c as u64)
            } else {
                h[124..136].iter().filter(|c| (b'0'..=b'7').contains(c)).fold(0u64, |a, &c| a << 3 | (c - b'0') as u64)
            };
            let at = pos + 512;
            match h[156] {
                b'L' => long = Some(text(&part(&self.file, at, size.min(4096))?)),
                b'x' => {
                    let b = part(&self.file, at, size.min(65_536))?;
                    let b = String::from_utf8_lossy(&b);
                    long = b.lines().find_map(|l| l.split_once(" path=")).map(|x| x.1.to_string()).or(long);
                }
                k => {
                    let (first, own) = (text(&h[345..500]), text(&h[..100]));
                    let name = long.take().unwrap_or(if first.is_empty() { own } else { format!("{first}/{own}") });
                    let e = |size, link, at| Entry { name, size, link, at, packed: size, deflated: false };
                    match k {
                        b'0' | 0 if size > 0 => self.entries.push(e(size, false, at)),
                        b'2' => self.entries.push(e(text(&h[157..257]).len() as u64, true, pos + 157)),
                        _ => {}
                    }
                }
            }
            pos = at + size.min(1 << 40).div_ceil(512) * 512;
        }
        Ok(())
    }
    /// What a file holds, or an error when that is more than `most`.
    pub fn read(&self, i: usize, most: u64) -> io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(self.entries[i].size.min(most).min(1 << 20) as usize);
        self.copy(i, &mut out, most)?;
        Ok(out)
    }
    /// Writes a file to another place, without holding all of it.
    pub fn copy(&self, i: usize, out: &mut impl io::Write, most: u64) -> io::Result<()> {
        let e = &self.entries[i];
        if e.size > most {
            return Err(wrong("too large"));
        }
        let mut at = e.at;
        if self.zip {
            let h = part(&self.file, at, 30)?;
            if !h.starts_with(b"PK\x03\x04") || h.len() < 30 {
                return Err(wrong("damaged"));
            }
            at += 30 + u16at(&h, 26).unwrap_or(0) as u64 + u16at(&h, 28).unwrap_or(0) as u64;
        }
        let mut f = &self.file;
        f.seek(SeekFrom::Start(at))?;
        let raw = f.take(e.packed);
        let n = if e.deflated {
            io::copy(&mut DeflateDecoder::new(raw).take(most + 1), out)?
        } else {
            io::copy(&mut raw.take(most + 1), out)?
        };
        if n > most {
            Err(wrong("too large"))
        } else {
            Ok(())
        }
    }
}

/// Writes zip files for the tests. Every second file is packed.
#[cfg(test)]
pub fn make_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write;
    let (mut out, mut list) = (vec![], vec![]);
    for (i, (name, data)) in files.iter().enumerate() {
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(data).unwrap();
        let (how, body) = if i % 2 == 1 { (8u16, z.finish().unwrap()) } else { (0, data.clone()) };
        let mut c = flate2::Crc::new();
        c.update(data);
        let mut mid = vec![];
        for v in [20u16, 0, how, 0, 0] {
            mid.extend(v.to_le_bytes());
        }
        for v in [c.sum(), body.len() as u32, data.len() as u32] {
            mid.extend(v.to_le_bytes());
        }
        mid.extend((name.len() as u16).to_le_bytes());
        let at = out.len() as u32;
        out.extend(b"PK\x03\x04");
        out.extend(&mid);
        out.extend([0, 0]);
        out.extend(name.as_bytes());
        out.extend(body);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&mid);
        list.extend([0; 12]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    let n = (files.len() as u16).to_le_bytes();
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([n, n].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(b: &[u8]) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("praxel-archive-{}-{n}", std::process::id()));
        std::fs::write(&p, b).unwrap();
        p
    }
    #[test]
    fn reads_what_it_wrote() {
        let big = vec![b'a'; 50_000];
        let z = make_zip(&[("a/one.txt", b"one".to_vec()), ("b\\two.txt", big.clone())]);
        // The same archive with a program in front of it.
        for b in [z.clone(), [vec![7; 1000], z.clone()].concat()] {
            let p = file(&[b"PK".to_vec(), b[2..].to_vec()].concat());
            let a = Archive::open(&p).unwrap();
            assert_eq!(a.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a/one.txt", "b/two.txt"]);
            if b.len() == z.len() {
                assert_eq!(a.read(0, 10).unwrap(), b"one");
                assert_eq!(a.read(1, 50_000).unwrap(), big);
            }
            assert!(a.read(1, 49_999).is_err(), "stops at the limit");
            std::fs::remove_file(p).unwrap();
        }
    }
    #[test]
    fn a_file_that_lies_about_its_size_is_refused() {
        let mut z = make_zip(&[("x", vec![]), ("bomb", vec![0; 3_000_000])]);
        let i = z.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        z[i + 24..i + 28].copy_from_slice(&100u32.to_le_bytes());
        let p = file(&z);
        let a = Archive::open(&p).unwrap();
        assert_eq!(a.entries[0].size, 100);
        assert!(a.read(0, 1000).is_err());
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn cut_or_changed_archives_never_break_it() {
        let z = make_zip(&[("a", b"some text".to_vec()), ("b", vec![9; 4000]), ("c/d", b"more".to_vec())]);
        for n in (0..z.len()).step_by(3) {
            let mut b = z.clone();
            b[n] ^= 0xff;
            for b in [&z[..n], &b[..]] {
                let p = file(b);
                if let Ok(a) = Archive::open(&p) {
                    for i in 0..a.entries.len() {
                        let _ = a.read(i, 10_000);
                    }
                }
                std::fs::remove_file(p).unwrap();
            }
        }
    }
    #[test]
    fn reads_tar_files() {
        let mut t = vec![];
        for (name, kind, data, to) in [
            ("svg/home.svg", b'0', &b"<svg/>"[..], ""),
            ("svg/house.svg", b'2', b"", "home.svg"),
            ("dir/", b'5', b"", ""),
        ] {
            let mut h = vec![0u8; 512];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
            h[156] = kind;
            h[157..157 + to.len()].copy_from_slice(to.as_bytes());
            h[257..262].copy_from_slice(b"ustar");
            t.extend(h);
            t.extend(data);
            t.resize(t.len().div_ceil(512) * 512, 0);
        }
        t.extend([0; 1024]);
        let p = file(&t);
        let a = Archive::open(&p).unwrap();
        assert_eq!(a.entries.len(), 2);
        assert_eq!(a.read(0, 100).unwrap(), b"<svg/>");
        assert!(a.entries[1].link);
        assert_eq!(a.read(1, 100).unwrap(), b"home.svg");
        std::fs::remove_file(p).unwrap();
    }
}
