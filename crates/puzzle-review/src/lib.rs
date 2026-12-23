//! The comments of `puzzle review`: what they are, where they are kept, and how they stay at
//! their place while the document changes.
//!
//! A [`Review`] holds the comment threads of one target. [`Store`] keeps it in a JSON file that
//! the review server and the command line change at the same time. [`anchor`] ties a thread to
//! the text it is about, and [`Review::track`] finds that text again after each build.

pub mod anchor;
mod store;

use std::time::{SystemTime, UNIX_EPOCH};

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_html::PageText;
use serde::{Deserialize, Serialize};

pub use anchor::{Anchor, Position};
pub use store::Store;

/// The `format` of the comment file and of `puzzle review list --json`.
pub const FORMAT: &str = "puzzle-review/v1";

/// The comments of one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub format: String,
    pub target: String,
    /// The number the next comment gets. Numbers are not used again.
    pub next: u64,
    pub comments: Vec<Comment>,
}

/// A comment and the replies to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    pub id: u64,
    pub resolved: bool,
    /// The text it is about; `None` for the whole document.
    pub anchor: Option<Anchor>,
    /// Oldest first. A draft is the last one.
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub author: Author,
    /// Unix seconds: when it was sent, or when the draft was started.
    pub at: u64,
    pub body: String,
    /// Written in the browser and not sent. Only the reviewer has drafts.
    pub draft: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Author {
    Reviewer,
    Agent,
}

/// Who a thread waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Turn {
    /// Nothing is sent yet.
    Draft,
    Agent,
    Reviewer,
    /// Resolved.
    Done,
}

impl Comment {
    /// The messages the other side can see.
    pub fn sent(&self) -> impl DoubleEndedIterator<Item = &Message> {
        self.messages.iter().filter(|m| !m.draft)
    }

    pub fn turn(&self) -> Turn {
        match self.sent().next_back() {
            None => Turn::Draft,
            Some(_) if self.resolved => Turn::Done,
            Some(last) if last.author == Author::Reviewer => Turn::Agent,
            Some(_) => Turn::Reviewer,
        }
    }

    fn draft(&self) -> Option<&Message> {
        self.messages.iter().find(|m| m.draft)
    }

    /// Whether there is a draft with something in it.
    pub fn has_text_draft(&self) -> bool {
        self.draft().is_some_and(|m| !m.body.trim().is_empty())
    }
}

/// Why a comment does not take a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentError {
    Missing,
    /// It is resolved.
    Resolved,
    /// Something written for it is not sent.
    Unsent,
}

impl CommentError {
    /// `E_REVIEW_COMMENT` for the comment `<target>/<id>`.
    pub fn diagnostic(self, target: &str, id: u64) -> Diagnostics {
        let problem = match self {
            CommentError::Missing => "does not exist",
            CommentError::Resolved => "is resolved",
            CommentError::Unsent => "has a draft that is not sent",
        };
        Diagnostic::new(
            codes::E_REVIEW_COMMENT,
            format!("comment {target}/{id} {problem}"),
        )
        .into()
    }
}

/// The time for [`Message::at`].
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Review {
    pub fn new(target: impl Into<String>) -> Self {
        Self {
            format: FORMAT.to_owned(),
            target: target.into(),
            next: 1,
            comments: Vec::new(),
        }
    }

    fn comment(&mut self, id: u64) -> Result<&mut Comment, CommentError> {
        self.comments
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or(CommentError::Missing)
    }

    /// The comment, when it is not resolved.
    fn open(&mut self, id: u64) -> Result<&mut Comment, CommentError> {
        let comment = self.comment(id)?;
        if comment.resolved {
            return Err(CommentError::Resolved);
        }
        Ok(comment)
    }

    /// Starts a thread with an empty draft and returns its number.
    pub fn add(&mut self, anchor: Option<Anchor>, now: u64) -> u64 {
        let id = self.next;
        self.next += 1;
        self.comments.push(Comment {
            id,
            resolved: false,
            anchor,
            messages: vec![draft(String::new(), now)],
        });
        id
    }

    /// Writes the draft of a thread.
    pub fn write_draft(&mut self, id: u64, body: &str, now: u64) -> Result<(), CommentError> {
        let comment = self.open(id)?;
        match comment.messages.iter_mut().find(|m| m.draft) {
            Some(message) => body.clone_into(&mut message.body),
            None => comment.messages.push(draft(body.to_owned(), now)),
        }
        Ok(())
    }

    /// Drops the draft of a thread, and the thread when nothing else is in it.
    pub fn drop_draft(&mut self, id: u64) -> Result<(), CommentError> {
        self.comment(id)?.messages.retain(|m| !m.draft);
        self.drop_empty();
        Ok(())
    }

    pub fn set_resolved(&mut self, id: u64, resolved: bool) -> Result<(), CommentError> {
        let comment = self.comment(id)?;
        if resolved && (comment.has_text_draft() || comment.turn() == Turn::Draft) {
            return Err(CommentError::Unsent);
        }
        comment.messages.retain(|m| !m.draft);
        comment.resolved = resolved;
        Ok(())
    }

    /// Sends every draft with something in it and drops the empty ones.
    pub fn submit(&mut self, now: u64) {
        for comment in &mut self.comments {
            comment
                .messages
                .retain(|m| !m.draft || !m.body.trim().is_empty());
            for message in comment.messages.iter_mut().filter(|m| m.draft) {
                message.draft = false;
                message.at = now;
            }
        }
        self.drop_empty();
    }

    /// Adds an answer of the agent to a thread that has been sent.
    pub fn reply(&mut self, id: u64, body: &str, now: u64) -> Result<(), CommentError> {
        let comment = self.open(id)?;
        if comment.turn() == Turn::Draft {
            // The agent does not see what is not sent.
            return Err(CommentError::Missing);
        }
        let message = Message {
            author: Author::Agent,
            at: now,
            body: body.to_owned(),
            draft: false,
        };
        let at = comment
            .messages
            .iter()
            .position(|m| m.draft)
            .unwrap_or(comment.messages.len());
        comment.messages.insert(at, message);
        Ok(())
    }

    /// Finds the text of every open comment in the page of a new build.
    pub fn track(&mut self, page: &PageText) {
        for comment in self.comments.iter_mut().filter(|c| !c.resolved) {
            if let Some(anchor) = &mut comment.anchor {
                anchor.track(page);
            }
        }
    }

    fn drop_empty(&mut self) {
        self.comments.retain(|c| !c.messages.is_empty());
    }
}

fn draft(body: String, now: u64) -> Message {
    Message {
        author: Author::Reviewer,
        at: now,
        body,
        draft: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bodies(review: &Review, id: u64) -> Vec<&str> {
        let comment = review.comments.iter().find(|c| c.id == id).unwrap();
        comment.messages.iter().map(|m| m.body.as_str()).collect()
    }

    #[test]
    fn a_thread_goes_from_draft_to_agent_to_reviewer_to_done() {
        let mut r = Review::new("spec");
        let id = r.add(None, 1);
        assert_eq!(r.comments[0].turn(), Turn::Draft);
        assert_eq!(r.reply(id, "x", 2), Err(CommentError::Missing));
        assert_eq!(r.set_resolved(id, true), Err(CommentError::Unsent));
        r.write_draft(id, "why?", 2).unwrap();
        r.submit(3);
        assert_eq!(r.comments[0].turn(), Turn::Agent);
        assert_eq!(r.comments[0].messages[0].at, 3);

        r.write_draft(id, "and how?", 4).unwrap();
        r.reply(id, "because", 5).unwrap();
        // The answer goes before what is still being written.
        assert_eq!(bodies(&r, id), ["why?", "because", "and how?"]);
        assert_eq!(r.comments[0].turn(), Turn::Reviewer);
        assert_eq!(r.set_resolved(id, true), Err(CommentError::Unsent));
        r.write_draft(id, " ", 6).unwrap();
        r.set_resolved(id, true).unwrap();
        assert_eq!(bodies(&r, id), ["why?", "because"]);
        assert_eq!(r.comments[0].turn(), Turn::Done);
        assert_eq!(r.reply(id, "x", 7), Err(CommentError::Resolved));
        assert_eq!(r.write_draft(id, "x", 7), Err(CommentError::Resolved));
        r.set_resolved(id, false).unwrap();
        assert_eq!(r.comments[0].turn(), Turn::Reviewer);
        assert_eq!(r.reply(9, "x", 7), Err(CommentError::Missing));
    }

    #[test]
    fn empty_threads_go_and_numbers_are_not_used_again() {
        let mut r = Review::new("spec");
        let first = r.add(None, 1);
        r.drop_draft(first).unwrap();
        let second = r.add(None, 1);
        r.submit(2);
        assert!(r.comments.is_empty());
        assert_eq!((first, second, r.next), (1, 2, 3));
    }
}
