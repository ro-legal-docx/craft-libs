use super::*;

#[test]
fn decodes_latin2_and_utf8() {
    let aff = b"SET ISO8859-2\nTRY a\n";
    let (a, d) = decode(aff, b"2\n\xbf\xf3\xb3w\n").unwrap();
    assert!(a.contains("TRY a"));
    assert_eq!(d, "2\nżółw\n");
    let (_, d) = decode("SET UTF-8\n".as_bytes(), "żółw".as_bytes()).unwrap();
    assert_eq!(d, "żółw");
    let (_, d) = decode(b"SET ISO8859-9\n", b"\xd0\xdd\xde\xf0\xfd\xfe\xd6\xe7").unwrap();
    assert_eq!(d, "ĞİŞğışÖç");
    assert!(decode(b"SET SHIFT_JIS\n", b"").is_err());
    assert!(decode(b"SET UTF-8\n", b"\xff\xfe").is_err());
}

#[test]
fn utf8_dictionaries_keep_single_byte_flags() {
    // The Hungarian dictionary is `SET UTF-8` but writes flags as single bytes above 0x7F,
    // which aren't UTF-8; each byte is one flag. Its `NAME` line is ISO 8859-2.
    let aff = b"SET UTF-8\nNAME Magyar helyes\xedr\xe1si\nAF 2\nAF \xd5a # 1\nAF \xe9 # 2\nSFX \xd5 Y 1\nSFX \xd5 0 ok/2 . 7\nSFX \xe9 Y 1\nSFX \xe9 0 ban .\nSFX a Y 1\nSFX a 0 at .\n";
    let dic = "2\nház/1\t1\nkert/\u{e9}\n".as_bytes();
    let (a, d) = decode(aff, dic).unwrap();
    assert!(a.contains("AF \u{d5}a # 1") && a.contains("AF \u{e9} # 2") && a.contains("SFX \u{d5} 0 ok/2 . 7"));
    assert!(d.contains("kert/\u{c3}\u{a9}"), "a UTF-8 é in the flags is two one-byte flags");
    let dict = crate::affix::AffixDict::from_hunspell(&a, &d, &[]).unwrap();
    assert!(dict.check("ház") && dict.check("házok") && dict.check("házokban") && dict.check("házat"));
    assert!(!dict.check("házban"));
    // `FLAG UTF-8` keeps the whole file UTF-8, and words must still be UTF-8.
    let (_, d) = decode(b"SET UTF-8\nFLAG UTF-8\n", "kert/\u{e9}\n".as_bytes()).unwrap();
    assert_eq!(d, "kert/\u{e9}\n");
    assert!(decode(b"SET UTF-8\nSFX a Y 1\nSFX a 0 \xe9 .\n", b"").is_err(), "an affix must be UTF-8");
    assert!(decode(b"SET UTF-8\n", b"1\nh\xe1z/a\n").is_err(), "a stem must be UTF-8");
}

#[test]
fn all_romanian_dictionary_extensions_are_considered() {
    assert_eq!(super::search::lo_ext_dirs_all(&["ro_RO", "ro-RO", "ro_MD", "ro"]).unwrap(), ["dict-ro", "dict-ro-RO", "dict-ro-MD"]);
}

    /// A portable package needs neither a saved folder nor an environment override. Exercise
    /// the real search path and reader with an original, tiny dictionary beside the test exe.
    #[cfg(windows)]
    #[test]
    fn portable_dictionary_is_found_beside_the_executable() {
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap().join("dictionaries");
        std::fs::create_dir_all(&dir).unwrap();
        // Both iterations share one PID and leave their files in place, reproducing a later
        // run encountering the previous pair without deleting or overwriting it.
        for _ in 0..2 {
            // Cargo may reuse the directory and Windows may reuse a PID. Leave earlier files
            // alone and choose a fresh pair; create_new below also refuses concurrent overwrites.
            let name = (0..u64::MAX)
                .map(|n| format!("portable_test_{}_{n}", std::process::id()))
                .find(|name| !dir.join(format!("{name}.aff")).exists() && !dir.join(format!("{name}.dic")).exists())
                .expect("a fresh dictionary name");
            let names = [name.as_str()];
            assert!(find(&names).is_none(), "no pair has been packaged yet");
            let aff = dir.join(format!("{name}.aff"));
            let dic = dir.join(format!("{name}.dic"));
            use std::io::Write;
            std::fs::File::create_new(&aff).unwrap().write_all(b"SET UTF-8\nSFX A Y 1\nSFX A 0 e .\n").unwrap();
            std::fs::File::create_new(&dic).unwrap().write_all(b"1\ndocument/A\n").unwrap();
            assert!(user_dirs().contains(&dir), "portable dictionaries must also outrank embedded English data");
            assert!(user_candidates(&names).contains(&(aff.clone(), dic.clone())));
            let (found_aff, found_dic) = find(&names).expect("the executable's dictionaries folder is searched");
            assert_eq!((&found_aff, &found_dic), (&aff, &dic));
            let dict = load(&found_aff, &found_dic).unwrap();
            assert!(dict.check("document") && dict.check("documente"));
            assert!(!dict.check("documant"));
        }
    }

