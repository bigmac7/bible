mod config;
mod db;
mod downloader;
mod errors;
mod getter;

use clap::{Parser, Subcommand};
use config::get_default_translation;
use downloader::{add_translations, get_remote_translations};
use errors::AppError;
use getter::{get_available_translations, get_chapter, get_verse, search};

#[derive(Parser)]
#[command(
    version,
    about,
    long_about = "A simple CLI for downloading and reading the Bible.\n\nENVIRONMENT:\n    BIBLE_DEFAULT_TRANSLATION    Sets the default translation to be installed on first run. Defaults to \"KJV\".",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Get a bible verse by book, chapter, and verse number
    Get {
        book: String,
        chapter: i32,
        verse: Option<i32>,

        /// The translation to use (e.g., KJV, ASV)
        #[arg(short, long)]
        translation: Option<String>,
    },

    /// Find verses containing all of the given words
    Search {
        /// The words to find, quoted if there are several (e.g., "living water")
        #[arg(allow_hyphen_values = true)]
        text: String,

        /// The translation to search (e.g., KJV, ASV)
        #[arg(short, long)]
        translation: Option<String>,

        /// The maximum number of verses to show
        #[arg(short, long, default_value_t = 20)]
        limit: u32,
    },

    /// Add one or more new translations by downloading them (see `bible list --remote`)
    Add {
        /// A list of translation abbreviations to add (e.g., ASV BBE)
        #[arg(required = true)]
        translations: Vec<String>,
    },

    /// Configure default settings
    Config {
        /// Set the default translation
        translation: Option<String>,
    },

    /// List all available translations in the database
    List {
        /// List the translations available for download instead
        #[arg(short, long)]
        remote: bool,
    },
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), AppError> {
    let cli = Cli::parse();

    // Needs neither the database nor the default translation
    if let Commands::List { remote: true } = &cli.command {
        let translations = get_remote_translations()?;
        println!("Available translations for download:");
        for t in translations {
            println!("- {}", t);
        }
        return Ok(());
    }

    let mut config = config::load_config()?;
    let default_translation = get_default_translation()?;
    let available_translations = get_available_translations().unwrap_or_default();

    if !available_translations.contains(&default_translation) {
        println!(
            "Default translation ({}) not found. Downloading and installing...",
            default_translation
        );
        add_translations(&vec![default_translation.clone()])?;
        config.default_translation = Some(default_translation.clone());
        config::save_config(&config)?;
        println!("Default translation installed.");
    }

    match &cli.command {
        Commands::Get {
            book,
            chapter,
            verse,
            translation,
        } => {
            let translation_to_use = match translation {
                Some(t) => t.clone(),
                None => get_default_translation()?,
            };

            if let Some(verse) = verse {
                let verses = get_verse(&translation_to_use, book, *chapter, *verse)?;
                for v in verses {
                    println!("{} ({})", v, translation_to_use);
                }
            } else {
                let verses = get_chapter(&translation_to_use, book, *chapter)?;
                for v in verses {
                    println!("{} ({})", v, translation_to_use);
                }
            }
        }
        Commands::Search {
            text,
            translation,
            limit,
        } => {
            let translation_to_use = match translation {
                Some(t) => t.clone(),
                None => get_default_translation()?,
            };

            let (verses, total) = search(&translation_to_use, text, *limit)?;
            if total == 0 {
                return Err(AppError::NotFound(format!(
                    "any verses matching '{}'",
                    text
                )));
            }
            for v in &verses {
                println!("{} ({})", v, translation_to_use);
            }
            if verses.len() < total {
                eprintln!(
                    "Showing {} of {} matches. Use --limit to see more.",
                    verses.len(),
                    total
                );
            }
        }
        Commands::Add { translations } => {
            add_translations(translations)?;
            if let Some(new_default) = translations.last() {
                let mut config = config::load_config()?;
                config.default_translation = Some(new_default.clone());
                config::save_config(&config)?;
                println!("Set '{}' as default translation.", new_default);
            }
        }
        Commands::Config { translation } => {
            let mut config = config::load_config()?;
            if let Some(new_default) = translation {
                config.default_translation = Some(new_default.clone());
                config::save_config(&config)?;
                println!("Set '{}' as default translation.", new_default);
            } else {
                let default = get_default_translation()?;
                println!("Current default translation: {}", default);
            }
        }
        Commands::List { .. } => {
            println!("Available translations:");
            let translations = get_available_translations()?;
            for t in translations {
                println!("- {}", t);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_get(args: &[&str]) -> Option<(String, i32, Option<i32>, Option<String>)> {
        let cli = Cli::try_parse_from(["bible", "get"].iter().chain(args)).ok()?;
        match cli.command {
            Commands::Get {
                book,
                chapter,
                verse,
                translation,
            } => Some((book, chapter, verse, translation)),
            _ => None,
        }
    }

    #[test]
    fn parses_references() {
        assert_eq!(
            parse_get(&["Genesis", "1", "2"]),
            Some(("Genesis".into(), 1, Some(2), None))
        );
        assert_eq!(
            parse_get(&["Song of Solomon", "3", "-t", "ASV"]),
            Some(("Song of Solomon".into(), 3, None, Some("ASV".into())))
        );
    }

    #[test]
    fn rejects_malformed_references() {
        for args in [
            &["Genesis"][..],
            &["Genesis", "one"],
            &["Genesis", "1:2"],
            &["Genesis", "1", "2", "3"],
        ] {
            assert_eq!(parse_get(args), None, "{args:?}");
        }
    }
}
