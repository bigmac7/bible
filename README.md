# Bible CLI

A simple command-line interface for downloading and reading the Bible.

This is simply a project for me to learn Rust, however if useful, let me know and I'll carry on maintaining it

## Features

*   Download and read the Bible from the command line.
*   Supports multiple translations.
*   Set a default translation.
*   Get a specific verse or a whole chapter.
*   Search for verses.
*   List available translations.
*   Configure the default translation via a config file or an environment variable.

## Installation

Download a prebuilt binary for Linux, macOS or Windows from the
[releases page](https://github.com/bigmac7/bible/releases). The Linux binary is built on
Ubuntu 24.04 and needs OpenSSL 3.

Or build it from source:

1.  Clone the repository:
    ```bash
    git clone https://github.com/bigmac7/bible.git
    ```
2.  Build the project:
    ```bash
    cd bible
    cargo build --release
    ```
3.  The executable will be in `target/release/bible`.

## Usage

### Get a verse

```bash
bible get <book> <chapter> <verse> [flags]
```

**Example:**

```bash
bible get Genesis 1 1
```

### Get a chapter

```bash
bible get <book> <chapter> [flags]
```

**Example:**

```bash
bible get Genesis 1
```

### Search

```bash
bible search <text> [flags]
```

**Example:**

```bash
bible search "living water"
bible search light --translation ASV --limit 5
```

This finds verses containing all of the words, in any order, with the best matches first. Case and
punctuation are ignored. The first search of a translation takes a little longer, as it adds a
search index to your database.

### Add a new translation

```bash
bible add <translation>...
```

**Example:**

```bash
bible add ASV BBE
```

### List available translations

```bash
bible list            # translations you have downloaded
bible list --remote   # translations you can download
```

If the remote list can't be fetched, the last downloaded copy is shown instead.

### Configure the default translation

You can set the default translation in three ways:

1.  **Using the `config` command:**
    ```bash
    bible config <translation>
    ```
    **Example:**
    ```bash
    bible config ASV
    ```
2.  **Using the configuration file:**

    Create a `config.json` file in the configuration directory (`~/.config/bible-cli/config.json` on Linux) with the following content:

    ```json
    {
      "TRANSLATION": "ASV"
    }
    ```

3.  **Using an environment variable:**

    Set the `BIBLE_DEFAULT_TRANSLATION` environment variable:

    ```bash
    export BIBLE_DEFAULT_TRANSLATION=ASV
    ```

## Available Translations

A list of available translations can be found by running `bible list --remote`.

