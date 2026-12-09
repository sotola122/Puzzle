import Puzzle.Text
import Puzzle.Counters

/-!
# Section numbers on heading lines

An executable model of `puzzle_fmt::sections::rewrite` and the loop of
`puzzle_fmt::sections::plan` around it. The Rust test `model_check` in
`puzzle-fmt` runs both on random heading lines and compares the results.
-/

namespace Puzzle.Headings

open Puzzle Puzzle.Counters

/-- `puzzle_fmt::NumberMode`. -/
inductive Mode where
  | keep | add | update | remove
  deriving DecidableEq, Repr

/-- `puzzle_fmt::NumberStyle`. -/
inductive Style where
  | dotted | plain
  deriving DecidableEq, Repr

/-- `puzzle_fmt::numbering::Action`. -/
inductive Action where
  | keep | strip | number
  deriving DecidableEq, Repr

/-- `puzzle_fmt::numbering::action`. -/
def action (mode : Mode) (depth level : Nat) : Action :=
  let d := if depth < 1 then 1 else if depth > 5 then 5 else depth
  let within := decide (level ≤ d + 1)
  match mode with
  | .keep => .keep
  | .remove => .strip
  | .add => if within then .number else .keep
  | .update => if within then .number else .strip

/-! ## Section numbers: `puzzle_fmt::number::section_number_len` -/

/-- A run of digits at the start of `s`: what follows it. -/
def digits (s : List Char) : Option (List Char) :=
  if s.takeWhile Char.isDigit = [] then none else some (s.dropWhile Char.isDigit)

/-- `parts` dot-separated runs of digits at the start of `s`: what follows them. -/
def numParts : Nat → List Char → Option (List Char)
  | 0, s => some s
  | 1, s => digits s
  | k + 2, s =>
    match digits s with
    | some ('.' :: r) => numParts (k + 1) r
    | _ => none

/-- Non-newline blanks: what follows a number. -/
def isBlank (c : Char) : Bool := c != '\n' && c != '\r' && isWs c

/-- The blanks at the start of `r` skipped, when there is at least one or `r`
is at a line break or at its end. -/
def blanksAfter (r : List Char) : Option (List Char) :=
  let r2 := r.dropWhile isBlank
  let atEnd := match r2 with
    | [] => true
    | c :: _ => c == '\n' || c == '\r'
  if (r.takeWhile isBlank) ≠ [] || atEnd then some r2 else none

/-- What follows the section number of `k + 1` parts at the start of `s` (with
a final dot when `dotted`) and the blanks after it. -/
def afterNumber (k : Nat) (dotted : Bool) (s : List Char) : Option (List Char) :=
  match numParts (k + 1) s with
  | none => none
  | some r =>
    if dotted then
      match r with
      | '.' :: r' => blanksAfter r'
      | _ => none
    else blanksAfter r

theorem digits_length {s r : List Char} (h : digits s = some r) : r.length < s.length := by
  unfold digits at h
  split at h
  · simp at h
  · simp only [Option.some.injEq] at h
    subst h
    have e := congrArg List.length (List.takeWhile_append_dropWhile (p := Char.isDigit) (l := s))
    rw [List.length_append] at e
    have : 0 < (s.takeWhile Char.isDigit).length := List.length_pos_iff.mpr (by assumption)
    omega

theorem numParts_length : ∀ (k : Nat) (s r : List Char), numParts (k + 1) s = some r →
    r.length < s.length
  | 0, s, r, h => digits_length h
  | k + 1, s, r, h => by
    simp only [numParts] at h
    split at h
    · rename_i r' hd
      have h1 := digits_length hd
      have h2 := numParts_length k r' r h
      simp at h1
      omega
    · simp at h

theorem blanksAfter_length {r r2 : List Char} (h : blanksAfter r = some r2) :
    r2.length ≤ r.length := by
  simp only [blanksAfter] at h
  by_cases hc : (decide (r.takeWhile isBlank ≠ []) ||
      match r.dropWhile isBlank with
      | [] => true
      | c :: _ => c == '\n' || c == '\r') = true
  · simp only [hc, ↓reduceIte] at h
    simp only [Option.some.injEq] at h
    subst h
    exact length_dropWhile_le _ _
  · simp only [hc] at h
    simp at h

theorem afterNumber_length {k : Nat} {d : Bool} {s r : List Char}
    (h : afterNumber k d s = some r) : r.length < s.length := by
  unfold afterNumber at h
  split at h
  · simp at h
  · rename_i r0 h0
    have := numParts_length k s r0 h0
    split at h
    · split at h
      · have := blanksAfter_length h
        simp at *
        omega
      · simp at h
    · have := blanksAfter_length h
      omega

/-- `strip_numbers`: all the leading section numbers of `k + 1` parts. -/
def stripAll (k : Nat) (dotted : Bool) (s : List Char) : List Char :=
  match _h : afterNumber k dotted s with
  | none => s
  | some r => stripAll k dotted r
termination_by s.length
decreasing_by exact afterNumber_length _h

/-! ## Anchors: `puzzle_fmt::sections::split_anchor` -/

/-- A character allowed in a `{#id}` anchor. -/
def idChar (c : Char) : Bool := c.isAlphanum || c == '_' || c == '-'

/-- `t = pre ++ "{#" ++ id ++ "}"` with a non-empty `id` of `idChar`s: `pre`.
Rust looks for the last `{#`; as `id` holds no `{`, it is the same one. -/
def anchorPre (t : List Char) : Option (List Char) :=
  match t.reverse with
  | '}' :: r =>
    match r.takeWhile idChar, r.dropWhile idChar with
    | _ :: _, '#' :: '{' :: preR => some preR.reverse
    | _, _ => none
  | _ => none

/-- Splits a trailing `{#id}` anchor, with the blanks around it, from `rest`. -/
def splitAnchor (rest : List Char) : List Char × List Char :=
  match anchorPre (trimEnd rest) with
  | some pre =>
    let te := (trimEnd pre).length
    (rest.take te, rest.drop te)
  | none => (rest, [])

/-! ## One heading line -/

/-- `number_text`: the parts joined by dots, with a final dot when dotted. -/
def numberText (ns : List Nat) (style : Style) : List Char :=
  ['.'].intercalate (ns.map decimal) ++ (match style with | .dotted => ['.'] | .plain => [])

/-- The title of a heading of `level`: the text of its line after the `#`s,
without the anchor and the section numbers. -/
def title (level : Nat) (style : Style) (rest : List Char) : List Char :=
  stripAll (level - 2) (style == .dotted) (splitAnchor rest).1

/-- The anchor of a heading, with the blanks around it. -/
def anchor (rest : List Char) : List Char := (splitAnchor rest).2

/-- A heading line of `level` split after its `#`s and the blanks after them,
or `none` when it is not an ATX heading line of that level. -/
def split (level : Nat) (line : List Char) : Option (List Char × List Char) :=
  let hashes := line.takeWhile (· == '#')
  let after := line.dropWhile (· == '#')
  let blanks := after.takeWhile isWs
  if level < 2 || 6 < level || hashes.length != level || blanks = [] then none
  else some (hashes ++ blanks, after.dropWhile isWs)

/-- The line with the number `num`, from its title `t` and anchor `a`. -/
def numberedOf (num head t a : List Char) : List Char :=
  trimEnd (if t = [] then head ++ num ++ a else head ++ num ++ ' ' :: (t ++ a))

/-- The line without a number, from its title `t` and anchor `a`. -/
def strippedOf (head t a : List Char) : List Char :=
  trimEnd (if t = [] then head ++ trimStart a else head ++ t ++ a)

/-- The line after `rewrite` (the same line when it stays as written) and the
counters after it. -/
def out (mode : Mode) (depth : Nat) (style : Style) (c : List Nat) (level : Nat)
    (line : List Char) : List Char × List Nat :=
  match split level line with
  | none => (line, c)
  | some (head, rest) =>
    match action mode depth level with
    | .keep => (line, c)
    | .number =>
      let c' := step c level
      (numberedOf (numberText (c'.take (level - 1)) style) head (title level style rest)
        (anchor rest), c')
    | .strip => (strippedOf head (title level style rest) (anchor rest), c)

/-- `plan` over the root-level ATX headings of a document, given as their level
(from the Markdown parser) and their line: the lines after it. The level of a
heading stays the same: the line keeps its `#`s. -/
def outs (mode : Mode) (depth : Nat) (style : Style) :
    List Nat → List (Nat × List Char) → List (Nat × List Char)
  | _, [] => []
  | c, (level, line) :: hs =>
    let (line', c') := out mode depth style c level line
    (level, line') :: outs mode depth style c' hs

/-- The heading lines after `format` with `mode`. -/
def apply (mode : Mode) (depth : Nat) (style : Style) (hs : List (Nat × List Char)) :
    List (Nat × List Char) :=
  outs mode depth style zero hs

/-- `plan`: the new text of each heading line, or `none` when it stays as written. -/
def plan (mode : Mode) (depth : Nat) (style : Style) (hs : List (Nat × List Char)) :
    List (Option (List Char)) :=
  List.zipWith (fun (h o : Nat × List Char) => if o.2 = h.2 then none else some o.2) hs
    (apply mode depth style hs)

end Puzzle.Headings
