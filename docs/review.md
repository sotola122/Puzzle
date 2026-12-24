# Reviewing

`puzzle review` opens a document in the browser so that a person can comment on it, and gives the comments to a coding agent with the source lines they are about. The agent changes the sources and answers; the page shows the new text and the answers.

![A page of puzzle review: the document with marked text on the left, the comments with their state, source lines and answers on the right](images/review.png)

## For the reviewer

```sh
puzzle review --target spec
```

The command prints the URL, opens the browser and runs until Ctrl-C. The page is the HTML of the document with a panel (its labels are Japanese). It is not written to `dist/`.

- Select text and press 「コメント」. Text in tables, code blocks, alerts and footnotes works too. For a figure, point at it and press the button in its corner. 「全体へのコメント」 is about the whole document.
- What you write is saved as a draft while you type. The agent sees it only after 「送信」, which sends all drafts at once. Ctrl+Enter (Cmd+Enter on macOS) closes the text field and keeps the draft.
- The colour of the mark in the text, and the state on the card, say who is next: 「agent の対応待ち」 or 「返信あり」. Answer with 「返信」, or close the thread with 「解決」. Only the page can resolve a comment.
- When a source changes, the page is built and loaded again. While a text field is open it waits and shows 「本文が更新されました」 instead.
- A comment follows its text. When the text was changed, the card shows the new one (「文が変わりました」). When the place cannot be told any more, the card says 「位置不明」 and keeps the last lines; the comment never moves to a similar sentence.
- 「lint の指摘」 lists what [`puzzle lint`](lint.md) finds. Press one to go to its place.

### From another machine

The server listens on `127.0.0.1` only. To read a document that is on another machine, forward the port and open `http://127.0.0.1:8000/`:

```sh
ssh -L 8000:127.0.0.1:8000 <host>
```

## For the agent

1. Start `puzzle review --target <id>` in the background and give the user the URL it prints. Leave it running.
2. When the user says that the comments are sent, run `puzzle review list --json`. To wait for them, run `puzzle review wait --json`; it ends when a comment needs an answer, or after `--timeout` seconds with an empty list.
3. Handle every comment whose `turn` is `agent`. Change the lines in `sources`. When `element` is there, the text is generated from the design model: change the YAML at `element.source`, not the Markdown. When `position` is `lost`, search for `quote` under `heading`.
4. Answer with `puzzle review reply <ID> "<what you changed and how>"`. Answer also when you change nothing, with the reason.
5. When two or more comments ask for the same thing, propose to the user a [`[[lint.forbid]]`](lint.md#allowed-and-forbidden-words) entry that finds it from now on.

There is no command that resolves a comment: whether the answer is good is the reviewer's decision.

## The comments as JSON

`puzzle review list --json` and `puzzle review wait --json` print:

```json
{
  "format": "puzzle-review/v1",
  "comments": [
    {
      "id": "spec/3",
      "target": "spec",
      "turn": "agent",
      "quote": "The interval is 60 s",
      "current": null,
      "heading": "2. Sending",
      "position": "found",
      "sources": [{ "file": "spec/src/sending.md", "first": 42, "last": 44 }],
      "element": null,
      "messages": [{ "author": "reviewer", "at": 1766467200, "body": "Can it be changed?" }]
    }
  ],
  "drafts": 0
}
```

| Key | Meaning |
| --- | --- |
| `id` | What `reply` takes: `<target>/<number>` |
| `turn` | `agent` when the last message is the reviewer's, `reviewer` when it is the agent's, `done` when it is resolved (only with `--all`) |
| `quote` | The text the reviewer selected; `null` for a comment on the whole document |
| `current` | What that text is now, when it was changed; empty when it was removed |
| `heading` | The heading above it, with the number of the output |
| `position` | `found`, `changed` or `lost`. With `lost`, the other values are the last known ones |
| `sources` | The lines of the block with the text. Two entries when the selection goes over two files, none for a footnote |
| `element` | The `id` and the `source` (`<file>:<line>`) of the design model element that a generated table row or diagram shows |
| `messages` | The thread, oldest first. `at` is in Unix seconds |
| `drafts` | How many comments the reviewer has written and not sent |

## Where the comments are

One file for each target, `.puzzle/_review/<id>.json`. `puzzle clean` leaves it alone. The directory is not under version control in a workspace that `puzzle init` made; to keep the comments in the repository, choose another one:

```toml
[review]
dir = "reviews"
```

The browser and the commands can change the file at the same time. A file that cannot be read stops both with `E_REVIEW_STORE` and is not overwritten.
