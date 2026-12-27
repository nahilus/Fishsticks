# Ask

A student types a question and gets, from top to bottom: the meaning of the word if the question is only a term, one or two scenes to try, the law behind it, and a passage of the textbook with its source. Nothing is written by a model. Every word shown is from the book, the notebook or our own scenes.

The panel is `crates/app/src/ask.rs`. Searching is `crates/ask`, which knows nothing about the app.

## Two ways to search

| | Needs | Finds |
| --- | --- | --- |
| By words | Nothing | Texts with the words of the question. Rare words count more (BM25) |
| By meaning | The model, 93 MB | Also texts that say it in other words: *fridge* finds refrigerators |

The app starts with the first. With the model there, meaning decides and shared words add a little. Below a set likeness nothing is shown, so a question about something else gets no answer.

`books/university-physics/questions.txt` has 66 questions as students type them, with the sections that answer them:

| | First passage is right | One of the first three is |
| --- | --- | --- |
| By words | 39 | 52 |
| By meaning, with words | 47 | 58 |

The weight of shared words was chosen on these same questions, so expect a little less on others. `cargo test --release -p fs-ask --test questions -- --include-ignored --nocapture` measures it, and prints what was missed.

## The book

*University Physics* by OpenStax, in `books/university-physics`. Its licence is CC BY-NC-SA 4.0, which differs from that of our code: read the [README](../../books/university-physics/README.md) there before using the text for anything else. Below every passage stand the author, the licence and the free address, as the publisher asks.

`tools/book` cuts the source of the book into passages of about 170 words that stay under one title, and turns its formulas into [our notation](../../topics/README.md).

    git clone --depth 1 https://github.com/openstax/osbooks-university-physics-bundle SOURCE
    cargo run --release -p book -- SOURCE books/university-physics/book.bin

## The model

[EmbeddingGemma 2](https://huggingface.co/google/embeddinggemma-2) by Google DeepMind, Apache 2.0. It turns a text into a direction, and like meanings into like directions. It cannot write. `crates/ask/src/mind.rs` runs the text part of it on the processor, on desktop and in the browser, a few layers a frame.

`tools/mind` makes three things:

    mind pack MODEL mind                             the model for the app
    mind book mind books/university-physics/vectors.bin       about 15 minutes on 4 cores
    mind texts mind target/ask-texts.tsv topics/vectors.bin   about half a minute

- **pack** keeps the text part, in 4 bits a number, and 44 thousand of its 262 thousand word pieces: the most usual in plain letters, and all that the book uses. 1.5 GB become 93 MB. Directions stay 0.99 alike.
- **book** must run again when `book.bin` changes, and after `pack` changes.
- **texts** should run after scenes, lessons or notes were added or changed. `cargo test -p fishsticks texts_for_the_model -- --ignored` writes the file it reads. Until then a new scene is not found by meaning, only by words.

### The download

The model is not part of the app or of the repository. The first question brings up a window that names the size and asks whether to download it. After a no, the app searches by words and keeps a button below the answers. Questions never leave the device.

| | Looks for the model | Keeps it |
| --- | --- | --- |
| Browser | In the folder `mind` beside `index.html` | In the browser's own storage for the page, if it allows one |
| Desktop | In `mind` beside the program, then in the person's data folder, then at `HOME` in `crates/app/src/mind.rs` | In the data folder, under `fishsticks/mind` |

`FISHSTICKS_MIND=http://localhost:8000/mind` makes the desktop app download from elsewhere, for trying it out. Where nothing is found, the app searches by words and does not mention a model. The vectors of the book are in the app itself, so the size named is all there is to download.
