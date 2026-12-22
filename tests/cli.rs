//! Runs the real binary against a local `bible.db`, which it prefers over the installed one.

use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A new directory with a small KJV and ASV database.
fn setup(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let conn = Connection::open(dir.join("bible.db")).unwrap();
    for (name, word) in [("KJV", "heaven"), ("ASV", "heavens")] {
        conn.execute_batch(&format!(
            "CREATE TABLE {name}_books (id INTEGER PRIMARY KEY, name TEXT);
             INSERT INTO {name}_books VALUES (1, 'Genesis'), (62, 'I John');
             CREATE TABLE {name}_verses
                (id INTEGER PRIMARY KEY, book_id INTEGER, chapter INTEGER, verse INTEGER, text TEXT);
             INSERT INTO {name}_verses (book_id, chapter, verse, text) VALUES
                (1, 1, 1, 'In the beginning God created the {word} and the earth.'),
                (1, 1, 2, 'And the earth was without form, and void.'),
                (1, 2, 1, 'Thus the {word} and the earth were finished.'),
                (62, 4, 8, 'He that loveth not knoweth not God; for God is love.');"
        ))
        .unwrap();
    }
    dir
}

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bible"));
    command
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("BIBLE_DEFAULT_TRANSLATION", "KJV")
        // Nothing listens here, so any attempt to use the network fails
        .env("HTTPS_PROXY", "http://127.0.0.1:1")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy");
    command
}

/// Returns stdout on success and stderr on failure.
fn run(command: &mut Command) -> Result<String, String> {
    let output = command.output().unwrap();
    if output.status.success() {
        Ok(String::from_utf8(output.stdout).unwrap())
    } else {
        Err(String::from_utf8(output.stderr).unwrap())
    }
}

fn bible(dir: &Path, args: &[&str]) -> Result<String, String> {
    run(&mut command(dir, args))
}

#[test]
fn gets_verses_and_chapters() {
    let dir = setup("get");
    assert_eq!(
        bible(&dir, &["get", "genesis", "1", "1"]).unwrap(),
        "In the beginning God created the heaven and the earth. (KJV)\n"
    );
    assert_eq!(
        bible(&dir, &["get", "Genesis", "2", "1", "-t", "asv"]).unwrap(),
        "Thus the heavens and the earth were finished. (asv)\n"
    );
    assert_eq!(
        bible(&dir, &["get", "Genesis", "1"]).unwrap(),
        "In the beginning God created the heaven and the earth. (KJV)\n\
         And the earth was without form, and void. (KJV)\n"
    );
    assert_eq!(
        bible(&dir, &["get", "Hezekiah", "1"]).unwrap_err(),
        "Error: Could not find book 'Hezekiah'.\n"
    );
}

#[test]
fn lists_downloaded_translations() {
    let dir = setup("list");
    assert_eq!(
        bible(&dir, &["list"]).unwrap(),
        "Available translations:\n- KJV\n- ASV\n"
    );
}

// The binary finds its config in XDG_CONFIG_HOME only on Linux
#[cfg(target_os = "linux")]
#[test]
fn chooses_default_translation() {
    let dir = setup("default");
    let verse = ["get", "Genesis", "1", "1"];
    let without_env = |args| run(command(&dir, args).env_remove("BIBLE_DEFAULT_TRANSLATION"));

    assert!(without_env(&verse).unwrap().ends_with("(KJV)\n"));
    without_env(&["config", "ASV"]).unwrap();
    assert!(without_env(&verse).unwrap().ends_with("(ASV)\n"));
    // The environment variable wins over the config file
    assert!(bible(&dir, &verse).unwrap().ends_with("(KJV)\n"));
}

#[cfg(target_os = "linux")]
#[test]
fn lists_remote_translations_offline() {
    let dir = setup("remote");
    let args = ["list", "--remote"];
    assert!(bible(&dir, &args)
        .unwrap_err()
        .contains("Could not connect"));

    let cache = dir.join("cache").join("bible-cli");
    fs::create_dir_all(&cache).unwrap();
    fs::write(
        cache.join("translation_list.md"),
        "- **WEB (en)**: World English Bible\n",
    )
    .unwrap();
    assert_eq!(
        bible(&dir, &args).unwrap(),
        "Available translations for download:\n- WEB (en): World English Bible\n"
    );
}

#[test]
fn searches_databases_that_have_no_index_yet() {
    let dir = setup("search");
    // Upstream databases contain several copies of every verse
    let conn = Connection::open(dir.join("bible.db")).unwrap();
    conn.execute_batch(
        "INSERT INTO KJV_verses (book_id, chapter, verse, text)
         SELECT book_id, chapter, verse, text FROM KJV_verses",
    )
    .unwrap();

    // The first search builds the index and the second reuses it
    for _ in 0..2 {
        assert_eq!(
            bible(&dir, &["search", "LOVE god"]).unwrap(),
            "I John 4:8 He that loveth not knoweth not God; for God is love. (KJV)\n"
        );
    }
    assert_eq!(
        bible(&dir, &["search", "heavens finished", "-t", "asv"]).unwrap(),
        "Genesis 2:1 Thus the heavens and the earth were finished. (asv)\n"
    );
    let limited = bible(&dir, &["search", "earth", "--limit", "2"]).unwrap();
    assert_eq!(limited.lines().count(), 2);

    // The index isn't mistaken for a translation, and the verses are untouched
    assert_eq!(
        bible(&dir, &["list"]).unwrap(),
        "Available translations:\n- KJV\n- ASV\n"
    );
    let verses: i32 = conn
        .query_row("SELECT COUNT(*) FROM KJV_verses", [], |row| row.get(0))
        .unwrap();
    assert_eq!(verses, 8);
}

#[test]
fn search_treats_input_as_plain_text() {
    let dir = setup("search-input");
    for text in [
        "\"god\"",
        "god\"",
        "god!",
        "(god",
        "god*",
        "^god",
        "-god",
        "+god",
        "text:",
        "god ' ;",
        "NOT",
        "AND",
        "OR",
        "NEAR(god, 2)",
        "!!!",
        "\"",
        "",
        " ",
        "{",
        "\\",
        "%",
        "--god",
    ] {
        match bible(&dir, &["search", text]) {
            Ok(_) => {}
            Err(e) => assert_eq!(
                e,
                format!("Error: Could not find any verses matching '{text}'.\n")
            ),
        }
    }
    assert_eq!(
        bible(&dir, &["search", "\"God, is love!"]).unwrap(),
        "I John 4:8 He that loveth not knoweth not God; for God is love. (KJV)\n"
    );
    assert_eq!(
        bible(&dir, &["search", "god", "-t", "x\"; --"]).unwrap_err(),
        "Error: Could not find translation 'x\"; --'.\n"
    );
}
