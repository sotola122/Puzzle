import Puzzle.Text

/-!
# Include expansion

An executable model of `puzzle_doc::assemble` without the image rewriting: the
fence scanner of `puzzle_doc::scan`, the `[include](path)` line pattern, the
blank-line trimming around an included text, and the cycle and missing-file
diagnostics. Files are named by the path relative to the directory of the
entry; the Rust test `lean_model` in `puzzle-doc` puts every file there.
-/

namespace Puzzle.Include

open Puzzle

/-! ## Fences: `puzzle_doc::scan` -/

/-- An opening or closing fence line. -/
structure FenceLine where
  marker : Char
  len : Nat
  /-- What follows the marker run, trimmed. -/
  rest : List Char

/-- `fence_line`. -/
def fenceLine (line : List Char) : Option FenceLine :=
  match trimStart line with
  | [] => none
  | m :: t =>
    if m != '`' && m != '~' then none
    else
      let len := 1 + (t.takeWhile (· == m)).length
      let rest := t.dropWhile (· == m)
      if len < 3 then none
      else if m == '`' && rest.contains '`' then none
      else some { marker := m, len, rest := trim rest }

/-- An open fence. -/
structure Open where
  marker : Char
  len : Nat
  html : Bool

/-- `LineKind`. -/
inductive Kind where
  | outside
  | delimiter
  | inside (html : Bool)
  deriving DecidableEq

/-- `Fences::step`: the kind of a line and the fence state after it. -/
def fenceStep (st : Option Open) (line : List Char) : Kind × Option Open :=
  match st, fenceLine line with
  | none, some f =>
    let html := f.rest.takeWhile (fun c => !isWs c) == "html".toList
    (.delimiter, some { marker := f.marker, len := f.len, html })
  | some o, some f =>
    if f.marker == o.marker && f.len ≥ o.len && f.rest.isEmpty then (.delimiter, none)
    else (.inside o.html, some o)
  | some o, none => (.inside o.html, some o)
  | none, none => (.outside, none)

/-! ## The include line -/

/-- ASCII case-insensitive comparison, as `(?i)` does for `include`. -/
def lowerEq (a b : List Char) : Bool := a.map Char.toLower == b

/-- The pattern `(?i)^\s*\[include\]\(([^)\s]+)(?:\s+"[^"]*")?\)\s*$`, then
`<path>` unwrapped: the path of an include line. -/
def includeTarget (line : List Char) : Option (List Char) :=
  match trimStart line with
  | '[' :: r =>
    if !lowerEq (r.take 7) "include".toList then none
    else
      match r.drop 7 with
      | ']' :: '(' :: r =>
        let inTarget := fun c => c != ')' && !isWs c
        let target := r.takeWhile inTarget
        let r2 := r.dropWhile inTarget
        let closes := fun (t : List Char) =>
          match t with
          | ')' :: tail => tail.all isWs
          | _ => false
        let titled :=
          (r2.takeWhile isWs) != [] &&
          match r2.dropWhile isWs with
          | '"' :: r4 => closes ((r4.dropWhile (· != '"')).drop 1) && (r4.dropWhile (· != '"')) != []
          | _ => false
        if target != [] && (closes r2 || titled) then
          match target with
          | '<' :: t => if t.getLast? == some '>' then some t.dropLast else some target
          | _ => some target
        else none
      | _ => none
  | _ => none

/-! ## Expansion -/

/-- File names with their contents. -/
abbrev Files := List (List Char × List Char)

def lookup (fs : Files) (n : List Char) : Option (List Char) :=
  (fs.find? (·.1 == n)).map (·.2)

/-- `str::split('\n')`. -/
def splitLines : List Char → List (List Char)
  | [] => [[]]
  | '\n' :: r => [] :: splitLines r
  | c :: r =>
    match splitLines r with
    | l :: ls => (c :: l) :: ls
    | [] => [[c]]

/-- The lines of a file: without a leading BOM, split at `\n`, each without a
trailing `\r`. -/
def fileLines (content : List Char) : List (List Char) :=
  let content := match content with
    | '\uFEFF' :: r => r
    | r => r
  (splitLines content).map fun l => if l.getLast? == some '\r' then l.dropLast else l

def isBlankLine (l : List Char) : Bool := (trim l).isEmpty

/-- The lines of an included text without the blank lines around it. -/
def trimBlank (ls : List (List Char)) : List (List Char) :=
  ((ls.dropWhile isBlankLine).reverse.dropWhile isBlankLine).reverse

inductive Code where
  | cycle
  | notFound
  deriving DecidableEq, Repr

/-- A diagnostic: its code, the include line it points at, and for a cycle the
chain of files from the entry. -/
structure Diag where
  code : Code
  file : List Char
  line : Nat
  chain : List (List Char)

/-- The result of expanding a file: its lines, the diagnostics, and the files
read in the order they were entered (with repetitions). -/
structure Out where
  lines : List (List Char)
  diags : List Diag
  trace : List (List Char)

def Out.append (a b : Out) : Out :=
  { lines := a.lines ++ b.lines, diags := a.diags ++ b.diags, trace := a.trace ++ b.trace }

/-- Files that are not on the include stack: the termination measure. -/
def free (fs : Files) (stack : List (List Char)) : Nat :=
  (fs.filter fun f => f.1 ∉ stack).length

theorem lookup_mem {fs : Files} {n : List Char} {c : List Char} (h : lookup fs n = some c) :
    ∃ f ∈ fs, f.1 = n := by
  simp only [lookup, Option.map_eq_some_iff] at h
  obtain ⟨f, hf, -⟩ := h
  exact ⟨f, List.mem_of_find?_eq_some hf, by simpa using List.find?_some hf⟩

theorem free_lt {fs : Files} {stack : List (List Char)} {n : List Char} {c : List Char}
    (h : lookup fs n = some c) (hn : n ∉ stack) : free fs (n :: stack) < free fs stack := by
  obtain ⟨f, hf, rfl⟩ := lookup_mem h
  have e : free fs (f.1 :: stack) =
      ((fs.filter fun g => g.1 ∉ stack).filter fun g => g.1 ≠ f.1).length := by
    simp only [free, List.filter_filter, List.mem_cons, not_or]
    congr 1
  rw [e, free]
  apply List.length_filter_lt_length_iff_exists.mpr
  exact ⟨f, List.mem_filter.mpr ⟨hf, by simpa using hn⟩, by simp⟩

mutual
/-- `Assembler::expand` of the file `p`; `stack` holds the files being
expanded, innermost first, and `at_` the include line that names `p`. -/
def expandFile (fs : Files) (stack : List (List Char)) (at_ : List Char × Nat)
    (p : List Char) : Out :=
  if _hp : p ∈ stack then
    { lines := [], diags := [⟨.cycle, at_.1, at_.2, stack.reverse ++ [p]⟩], trace := [] }
  else
    match _hl : lookup fs p with
    | none => { lines := [], diags := [⟨.notFound, at_.1, at_.2, []⟩], trace := [] }
    | some content =>
      Out.append { lines := [], diags := [], trace := [p] }
        (expandLines fs (p :: stack) p (fileLines content) 1 none)
termination_by (free fs stack, 0, 0)
decreasing_by exact Prod.Lex.left _ _ (free_lt _hl _hp)

/-- The lines of the file `cur` from line number `lno` on, in fence state `st`. -/
def expandLines (fs : Files) (stack : List (List Char)) (cur : List Char) :
    List (List Char) → Nat → Option Open → Out
  | [], _, _ => { lines := [], diags := [], trace := [] }
  | line :: ls, lno, st =>
    let (kind, st') := fenceStep st line
    let here : Out :=
      match kind, includeTarget line with
      | .outside, some target =>
        let inner := expandFile fs stack (cur, lno) target
        { inner with lines := [] :: trimBlank inner.lines ++ [[]] }
      | _, _ => { lines := [line], diags := [], trace := [] }
    Out.append here (expandLines fs stack cur ls (lno + 1) st')
termination_by ls => (free fs stack, 1, ls.length)
end

/-- Keeps the first occurrence of each element. -/
def firstOccurrences : List (List Char) → List (List Char) → List (List Char)
  | _, [] => []
  | seen, x :: xs =>
    if x ∈ seen then firstOccurrences seen xs else x :: firstOccurrences (x :: seen) xs

/-- `assemble` of the entry `entry`: the text and the files read, or the
diagnostics. -/
def assemble (fs : Files) (entry : List Char) :
    Except (List Diag) (List Char × List (List Char)) :=
  let out := expandFile fs [] ([], 0) entry
  if out.diags.isEmpty then .ok (['\n'].intercalate out.lines, firstOccurrences [] out.trace)
  else .error out.diags

end Puzzle.Include
