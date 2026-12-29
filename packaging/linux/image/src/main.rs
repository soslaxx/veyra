use backhand::{
    FilesystemCompressor, FilesystemReader, FilesystemWriter, InnerNode, NodeHeader,
    compression::Compressor,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{BufReader, Cursor, Read, Write},
    path::Path,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = fs::read(
        std::env::args_os()
            .nth(1)
            .expect("Pass the official x86_64 type2-runtime"),
    )?;
    assert_eq!(
        format!("{:x}", Sha256::digest(&runtime)),
        "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46"
    );
    assert_eq!(&runtime[8..11], b"AI\x02");
    let mut image = FilesystemWriter::default();
    let bin = NodeHeader::new(0o755, 0, 0, 0);
    let file = NodeHeader::new(0o644, 0, 0, 0);
    image.set_root_mode(0o755);
    image.set_compressor(FilesystemCompressor::new(Compressor::Gzip, None)?);
    for dir in ["usr", "usr/bin", "usr/libexec", "licenses"] {
        image.push_dir(dir, bin)?;
    }
    let src = Path::new("target/x86_64-unknown-linux-gnu/debug");
    let execs = [
        ("veyra", "usr/bin/veyra"),
        ("veyra-awg", "usr/libexec/veyra-awg"),
        ("veyra-helper", "usr/libexec/veyra-helper"),
    ];
    for (name, dst) in execs {
        image.push_file_from_path(src.join(name), dst, bin)?;
    }
    for (path, dst) in [
        ("README.md", "README.md"),
        (
            "packaging/linux/image/Runtime-LICENSE.txt",
            "licenses/AppImage.txt",
        ),
        ("LICENSE", "licenses/LICENSE"),
        ("THIRD_PARTY_NOTICES", "licenses/THIRD_PARTY_NOTICES"),
        ("vendor/amneziawg-go/LICENSE", "licenses/AmneziaWG.txt"),
        ("assets/icons/LICENSE", "licenses/Lucide.txt"),
        ("assets/fonts/onest/OFL.txt", "licenses/OFL.txt"),
        ("assets/map/SOURCE.md", "licenses/NaturalEarth.md"),
        ("assets/veyra.png", "veyra.png"),
    ] {
        image.push_file_from_path(path, dst, file)?;
    }
    let desktop =
        fs::read_to_string("packaging/linux/veyra.desktop")?.replace("/usr/bin/veyra", "veyra");
    image.push_file(Cursor::new(desktop.into_bytes()), "veyra.desktop", file)?;
    image.push_symlink("veyra.png", ".DirIcon", bin)?;
    image.push_file(
        Cursor::new(b"#!/bin/sh\nexec \"$(dirname \"$0\")/usr/bin/veyra\" \"$@\"\n".to_vec()),
        "AppRun",
        bin,
    )?;
    let dst = "dist/Veyra-x86_64.AppImage";
    let mut output = File::create(dst)?;
    output.write_all(&runtime)?;
    image.write_with_offset(&mut output, runtime.len() as u64)?;
    output.sync_all()?;
    drop(output);
    let check = FilesystemReader::from_reader_with_offset(
        BufReader::new(File::open(dst)?),
        runtime.len() as u64,
    )?;
    for (name, dst) in execs {
        let n = check
            .files()
            .find(|n| n.fullpath.ends_with(dst))
            .expect("missing executable");
        assert_eq!(n.header.permissions & 0o777, 0o755);
        let InnerNode::File(f) = &n.inner else {
            panic!("not a file")
        };
        let mut data = vec![];
        check.file(f).reader_checked()?.read_to_end(&mut data)?;
        assert_eq!(
            Sha256::digest(data),
            Sha256::digest(fs::read(src.join(name))?)
        );
        println!("Verified {dst}");
    }
    Ok(())
}
