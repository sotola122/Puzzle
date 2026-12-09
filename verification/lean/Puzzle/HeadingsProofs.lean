import Puzzle.Headings

/-!
# Section numbers are idempotent

For heading lines without line breaks (a heading is one line):

* `add_idempotent`: `format` with `Add` twice is `format` with `Add` once.
* `update_idempotent`: the same for `Update`.
* `remove_add`: `Remove` after `Add` is `Remove`.
* `update_add`: `Update` after `Add` is `Update`.

Every pass reads the title of a heading (its text without the anchor and the
section numbers of its level) and its anchor, and writes them back with or
without a number. The proofs show that reading a written line gives back a title
and an anchor that write the same lines (`reparse_numbered`, `reparse_stripped`).
-/

namespace Puzzle.Headings

open Puzzle Puzzle.Counters

/-! ## Lists -/

theorem takeWhile_append_of_all {α} {p : α → Bool} {u v : List α} (h : ∀ c ∈ u, p c = true) :
    (u ++ v).takeWhile p = u ++ v.takeWhile p := by
  induction u with
  | nil => rfl
  | cons a u ih => simp_all

theorem dropWhile_append_of_all {α} {p : α → Bool} {u v : List α} (h : ∀ c ∈ u, p c = true) :
    (u ++ v).dropWhile p = v.dropWhile p := by
  induction u with
  | nil => rfl
  | cons a u ih => simp_all

theorem takeWhile_of_head {α} {p : α → Bool} {c : α} {v : List α} (h : p c = false) :
    (c :: v).takeWhile p = [] := by simp [h]

theorem dropWhile_of_head {α} {p : α → Bool} {c : α} {v : List α} (h : p c = false) :
    (c :: v).dropWhile p = c :: v := by simp [h]

theorem mem_takeWhile {α} {p : α → Bool} {l : List α} {x : α} (h : x ∈ l.takeWhile p) :
    p x = true := by
  induction l with
  | nil => simp at h
  | cons a l ih =>
    simp only [List.takeWhile_cons] at h
    split at h
    · simp at h; rcases h with rfl | h <;> simp_all
    · simp at h

theorem head_dropWhile {α} {p : α → Bool} {l : List α} {c : α}
    (h : (l.dropWhile p).head? = some c) : p c = false := by
  have := List.head?_dropWhile_not p l
  rw [h] at this
  exact this

/-- No line break: a heading is one line. -/
def NoBreak (s : List Char) : Prop := ∀ c ∈ s, c ≠ '\n' ∧ c ≠ '\r'

def AllWs (s : List Char) : Prop := ∀ c ∈ s, isWs c = true

/-- `s` is empty or starts with a character that is not a blank. -/
def HeadOk (s : List Char) : Prop := ∀ c, s.head? = some c → isWs c = false

theorem NoBreak.suffix {p s : List Char} (h : NoBreak (p ++ s)) : NoBreak s :=
  fun c hc => h c (by simp [hc])

theorem NoBreak.prefix {p s : List Char} (h : NoBreak (p ++ s)) : NoBreak p :=
  fun c hc => h c (by simp [hc])

theorem isBlank_of_noBreak {c : Char} (h : c ≠ '\n' ∧ c ≠ '\r') : isBlank c = isWs c := by
  simp [isBlank, h.1, h.2]

/-! ## Trimming -/

/-- The blanks at the end of `z`. -/
def wsSuffix (z : List Char) : List Char := (z.reverse.takeWhile isWs).reverse

theorem trimEnd_append_wsSuffix (z : List Char) : trimEnd z ++ wsSuffix z = z := by
  simp only [trimEnd, wsSuffix, ← List.reverse_append, List.takeWhile_append_dropWhile,
    List.reverse_reverse]

theorem allWs_wsSuffix (z : List Char) : AllWs (wsSuffix z) := by
  intro c hc
  simp only [wsSuffix, List.mem_reverse] at hc
  exact mem_takeWhile hc

theorem trimEnd_append_ws {u w : List Char} (hw : AllWs w) : trimEnd (u ++ w) = trimEnd u := by
  simp only [trimEnd, List.reverse_append]
  rw [dropWhile_append_of_all (by simpa [AllWs] using hw)]

theorem trimEnd_of_all {x : List Char} (h : ∀ c ∈ x, isWs c = false) : trimEnd x = x := by
  unfold trimEnd
  cases hx : x.reverse with
  | nil => simp [List.reverse_eq_nil_iff.mp hx]
  | cons a r =>
    have ha : isWs a = false := h a (by rw [← List.mem_reverse, hx]; simp)
    rw [dropWhile_of_head ha, ← hx, List.reverse_reverse]

theorem trimEnd_snoc {u : List Char} {c : Char} (hc : isWs c = false) :
    trimEnd (u ++ [c]) = u ++ [c] := by
  simp [trimEnd, hc]

theorem trimEnd_append_of_ne {u v : List Char} (hv : trimEnd v ≠ []) :
    trimEnd (u ++ v) = u ++ trimEnd v := by
  simp only [trimEnd, List.reverse_append] at *
  rw [List.dropWhile_append]
  have : (v.reverse.dropWhile isWs).isEmpty = false := by
    simpa [List.isEmpty_iff] using hv
  simp [this]

theorem trimEnd_cons_ne {c : Char} {v : List Char} (hc : isWs c = false) :
    trimEnd (c :: v) ≠ [] := by
  simp only [trimEnd, List.reverse_cons, ne_eq, List.reverse_eq_nil_iff]
  rw [List.dropWhile_append]
  split <;> simp_all

theorem dropWhile_dropWhile {α} (p : α → Bool) (l : List α) :
    (l.dropWhile p).dropWhile p = l.dropWhile p := by
  induction l with
  | nil => rfl
  | cons a l ih =>
    by_cases h : p a <;> simp_all

theorem trimEnd_trimEnd (s : List Char) : trimEnd (trimEnd s) = trimEnd s := by
  simp [trimEnd, dropWhile_dropWhile]

theorem trimEnd_append_trimEnd (x z : List Char) : trimEnd (x ++ trimEnd z) = trimEnd (x ++ z) := by
  conv => rhs; rw [← trimEnd_append_wsSuffix z, ← List.append_assoc]
  rw [trimEnd_append_ws (allWs_wsSuffix z)]

theorem trimEnd_nil : trimEnd [] = [] := rfl

/-! ## Anchors -/

/-- `{#id}`. -/
def core (id : List Char) : List Char := '{' :: '#' :: (id ++ ['}'])

/-- An anchor id: not empty, letters, digits, `_` and `-`. -/
def IdOk (id : List Char) : Prop := id ≠ [] ∧ ∀ c ∈ id, idChar c = true

theorem anchorPre_core {u id : List Char} (h : IdOk id) : anchorPre (u ++ core id) = some u := by
  obtain ⟨hne, hall⟩ := h
  have hrev : (u ++ core id).reverse = '}' :: (id.reverse ++ '#' :: '{' :: u.reverse) := by
    simp [core, List.reverse_append]
  have ht : (id.reverse ++ '#' :: '{' :: u.reverse).takeWhile idChar = id.reverse := by
    rw [takeWhile_append_of_all (by simpa using hall), takeWhile_of_head (by decide)]
    simp
  have hd : (id.reverse ++ '#' :: '{' :: u.reverse).dropWhile idChar = '#' :: '{' :: u.reverse := by
    rw [dropWhile_append_of_all (by simpa using hall), dropWhile_of_head (by decide)]
  unfold anchorPre
  rw [hrev]
  simp only [ht, hd]
  cases hr : id.reverse with
  | nil => simp_all
  | cons a r => simp

theorem anchorPre_some {t q : List Char} (h : anchorPre t = some q) :
    ∃ id, IdOk id ∧ t = q ++ core id := by
  unfold anchorPre at h
  split at h
  · rename_i r hr
    split at h
    · rename_i a as preR ht hd
      simp only [Option.some.injEq] at h
      subst h
      have hid : IdOk (a :: as).reverse := by
        refine ⟨by simp, fun c hc => ?_⟩
        exact mem_takeWhile (p := idChar) (l := r) (by rw [ht]; exact List.mem_reverse.mp hc)
      refine ⟨_, hid, ?_⟩
      have e := List.takeWhile_append_dropWhile (p := idChar) (l := r)
      rw [ht, hd] at e
      have ht' : t = ('}' :: r).reverse := by rw [← hr, List.reverse_reverse]
      rw [ht', ← e]
      simp [core]
    · simp at h
  · simp at h

theorem anchorPre_nil : anchorPre [] = none := rfl

theorem anchorPre_append {p x q : List Char} (h : anchorPre x = some q) :
    anchorPre (p ++ x) = some (p ++ q) := by
  obtain ⟨id, hid, rfl⟩ := anchorPre_some h
  rw [← List.append_assoc, anchorPre_core hid]

theorem anchorPre_of_not_mem {t : List Char} (h : '}' ∉ t) : anchorPre t = none := by
  cases hq : anchorPre t with
  | none => rfl
  | some q =>
    obtain ⟨id, -, rfl⟩ := anchorPre_some hq
    simp [core] at h

theorem anchorPre_space {p x : List Char} (h : anchorPre x = none) :
    anchorPre (p ++ ' ' :: x) = none := by
  cases hq : anchorPre (p ++ ' ' :: x) with
  | none => rfl
  | some q =>
    obtain ⟨id, ⟨hne, hall⟩, he⟩ := anchorPre_some hq
    have hsp : ' ' ∉ core id := by
      simp only [core, List.mem_cons, List.mem_append, not_or]
      refine ⟨by decide, by decide, fun hm => ?_, by simp⟩
      have := hall ' ' hm
      revert this
      decide
    rcases List.append_eq_append_iff.mp he with ⟨a, -, ha⟩ | ⟨b, -, hb⟩
    · cases a with
      | nil =>
        simp only [List.nil_append] at ha
        exact absurd (by rw [← ha]; simp) hsp
      | cons a a' =>
        simp only [List.cons_append, List.cons.injEq] at ha
        obtain ⟨-, rfl⟩ := ha
        rw [anchorPre_core ⟨hne, hall⟩] at h
        simp at h
    · exact absurd (by rw [hb]; simp) hsp

theorem noAnchor_suffix {p t : List Char} (h : anchorPre (trimEnd (p ++ t)) = none) :
    anchorPre (trimEnd t) = none := by
  by_cases ht : trimEnd t = []
  · rw [ht]; rfl
  · rw [trimEnd_append_of_ne ht] at h
    cases hq : anchorPre (trimEnd t) with
    | none => rfl
    | some q => rw [anchorPre_append hq] at h; simp at h

theorem splitAnchor_of {u b id w : List Char} (hu : trimEnd u = u) (hb : AllWs b)
    (hid : IdOk id) (hw : AllWs w) :
    splitAnchor (u ++ (b ++ (core id ++ w))) = (u, b ++ (core id ++ w)) := by
  have h1 : trimEnd (u ++ (b ++ (core id ++ w))) = (u ++ b) ++ core id := by
    rw [show u ++ (b ++ (core id ++ w)) = ((u ++ b) ++ core id) ++ w by simp,
      trimEnd_append_ws hw]
    rw [show (u ++ b) ++ core id = ((u ++ b) ++ '{' :: '#' :: id) ++ ['}'] by simp [core]]
    exact trimEnd_snoc (by decide)
  have h2 : (trimEnd (u ++ b)).length = u.length := by rw [trimEnd_append_ws hb, hu]
  have h3 : anchorPre (u ++ b ++ core id) = some (u ++ b) := anchorPre_core hid
  unfold splitAnchor
  rw [h1, h3]
  simp only [h2]
  simp

theorem splitAnchor_none {r : List Char} (h : anchorPre (trimEnd r) = none) :
    splitAnchor r = (r, []) := by
  simp [splitAnchor, h]

/-- What `splitAnchor` makes of a heading's text: no anchor, or an anchor with
the blanks around it after a text that does not end with a blank. -/
theorem splitAnchor_cases (R : List Char) :
    (anchor R = [] ∧ (splitAnchor R).1 = R ∧ anchorPre (trimEnd R) = none) ∨
    (∃ b id w, AllWs b ∧ IdOk id ∧ AllWs w ∧ anchor R = b ++ (core id ++ w) ∧
      R = (splitAnchor R).1 ++ anchor R ∧ trimEnd (splitAnchor R).1 = (splitAnchor R).1) := by
  cases h : anchorPre (trimEnd R) with
  | none => left; simp [anchor, splitAnchor_none h]
  | some pre =>
    right
    obtain ⟨id, hid, he⟩ := anchorPre_some h
    have hR : R = trimEnd pre ++ (wsSuffix pre ++ (core id ++ wsSuffix R)) := by
      conv => lhs; rw [← trimEnd_append_wsSuffix R, he, ← trimEnd_append_wsSuffix pre]
      simp
    have hs : splitAnchor R = (trimEnd pre, wsSuffix pre ++ (core id ++ wsSuffix R)) := by
      unfold splitAnchor
      rw [h]
      simp only
      conv => lhs; rw [hR]
      simp
    refine ⟨wsSuffix pre, id, wsSuffix R, allWs_wsSuffix _, hid, allWs_wsSuffix _, ?_, ?_, ?_⟩
    · simp [anchor, hs]
    · simp only [anchor, hs]; exact hR
    · simp [hs, trimEnd_trimEnd]

/-! ## Section numbers -/

/-- The number `numberText` writes for a heading whose numbers have `k + 1` parts. -/
def Shaped (k : Nat) (style : Style) (num : List Char) : Prop :=
  ∃ ns : List Nat, ns.length = k + 1 ∧ num = numberText ns style

def numCore (ns : List Nat) : List Char := ['.'].intercalate (ns.map decimal)

theorem numberText_eq (ns : List Nat) (style : Style) :
    numberText ns style = numCore ns ++ (match style with | .dotted => ['.'] | .plain => []) := rfl

theorem numCore_chars : ∀ (ns : List Nat), ∀ c ∈ numCore ns, c.isDigit = true ∨ c = '.'
  | [] => by simp [numCore]
  | [n] => by
    intro c hc
    simp only [numCore, List.map_cons, List.map_nil, List.intercalate_singleton] at hc
    exact Or.inl (decimal_isDigit n c hc)
  | n :: m :: ns => by
    intro c hc
    simp only [numCore, List.map_cons, List.intercalate_cons_cons, List.mem_append] at hc
    rcases hc with (hc | hc) | hc
    · exact Or.inl (decimal_isDigit n c hc)
    · simp at hc; exact Or.inr hc
    · exact numCore_chars (m :: ns) c (by simpa [numCore] using hc)

theorem shaped_chars {k : Nat} {style : Style} {num : List Char} (h : Shaped k style num) :
    ∀ c ∈ num, c.isDigit = true ∨ c = '.' := by
  obtain ⟨ns, -, rfl⟩ := h
  intro c hc
  rw [numberText_eq] at hc
  simp only [List.mem_append] at hc
  rcases hc with hc | hc
  · exact numCore_chars ns c hc
  · cases style <;> simp_all

theorem numCore_ne_nil : ∀ {ns : List Nat}, ns ≠ [] → numCore ns ≠ []
  | [], h => absurd rfl h
  | [n], _ => by simp [numCore, decimal_ne_nil]
  | n :: m :: ns, _ => by simp [numCore, List.intercalate_cons_cons, decimal_ne_nil]

theorem isWs_of_shaped {c : Char} (h : c.isDigit = true ∨ c = '.') : isWs c = false := by
  rcases h with h | rfl
  · exact isWs_digit h
  · decide

theorem shaped_head {k : Nat} {style : Style} {num : List Char} (h : Shaped k style num) :
    ∃ c r, num = c :: r ∧ isWs c = false := by
  have hne : num ≠ [] := by
    obtain ⟨ns, hl, rfl⟩ := h
    have : ns ≠ [] := by intro e; simp [e] at hl
    have := numCore_ne_nil this
    simp_all [numberText_eq]
  cases hnum : num with
  | nil => exact absurd hnum hne
  | cons c r => exact ⟨c, r, rfl, isWs_of_shaped (shaped_chars h c (by simp [hnum]))⟩

theorem trimEnd_shaped {k : Nat} {style : Style} {num : List Char} (h : Shaped k style num) :
    trimEnd num = num :=
  trimEnd_of_all fun c hc => isWs_of_shaped (shaped_chars h c hc)

theorem anchorPre_shaped {k : Nat} {style : Style} {num : List Char} (h : Shaped k style num) :
    anchorPre num = none :=
  anchorPre_of_not_mem fun hm => by
    have := shaped_chars h '}' hm
    revert this
    decide

theorem digits_decimal_append {n : Nat} {x : List Char}
    (hx : ∀ c, x.head? = some c → c.isDigit = false) : digits (decimal n ++ x) = some x := by
  have hall := decimal_isDigit n
  have hne := decimal_ne_nil n
  unfold digits
  rw [takeWhile_append_of_all hall, dropWhile_append_of_all hall]
  cases x with
  | nil => simp [hne]
  | cons c x =>
    have := hx c rfl
    simp [takeWhile_of_head this, dropWhile_of_head this, hne]

theorem numParts_core : ∀ (ns : List Nat) (k : Nat) (x : List Char), ns.length = k + 1 →
    (∀ c, x.head? = some c → c.isDigit = false) → numParts (k + 1) (numCore ns ++ x) = some x
  | [], _, _, h, _ => by simp at h
  | [n], k, x, h, hx => by
    simp only [List.length_cons, List.length_nil, Nat.zero_add] at h
    have hk : k = 0 := by omega
    subst hk
    simp [numParts, numCore, digits_decimal_append hx]
  | n :: m :: ns, k, x, h, hx => by
    cases k with
    | zero => simp at h
    | succ k =>
      have ih := numParts_core (m :: ns) k x (by simp at h ⊢; omega) hx
      simp only [numCore, List.map_cons, List.intercalate_cons_cons, List.append_assoc,
        List.cons_append] at ih ⊢
      simp only [numParts]
      rw [digits_decimal_append (by simp)]
      exact ih

theorem afterNumber_shaped {k : Nat} {style : Style} {num x : List Char} (h : Shaped k style num)
    (hx : ∀ c, x.head? = some c → c.isDigit = false) :
    afterNumber k (style == .dotted) (num ++ x) = blanksAfter x := by
  obtain ⟨ns, hl, rfl⟩ := h
  cases style with
  | dotted =>
    have := numParts_core ns k ('.' :: x) hl (by simp)
    simp only [numberText_eq, List.append_assoc, List.singleton_append] at this ⊢
    simp [afterNumber, this]
  | plain =>
    have := numParts_core ns k x hl hx
    simp only [numberText_eq, List.append_nil] at this ⊢
    simp [afterNumber, this]

theorem blanksAfter_nil : blanksAfter [] = some [] := rfl

theorem blanksAfter_space {t : List Char} (ht : ∀ c, t.head? = some c → isBlank c = false) :
    blanksAfter (' ' :: t) = some t := by
  have hd : t.dropWhile isBlank = t := by
    cases t with
    | nil => rfl
    | cons c t => exact dropWhile_of_head (ht c rfl)
  simp [blanksAfter, isBlank, isWs, hd]

theorem afterNumber_nil (k : Nat) (d : Bool) : afterNumber k d [] = none := by
  cases k <;> simp [afterNumber, numParts, digits]

theorem stripAll_of_none {k : Nat} {d : Bool} {s : List Char} (h : afterNumber k d s = none) :
    stripAll k d s = s := by
  rw [stripAll]; split <;> simp_all

theorem stripAll_of_some {k : Nat} {d : Bool} {s r : List Char}
    (h : afterNumber k d s = some r) : stripAll k d s = stripAll k d r := by
  rw [stripAll]; split <;> simp_all

theorem stripAll_nil (k : Nat) (d : Bool) : stripAll k d [] = [] :=
  stripAll_of_none (afterNumber_nil k d)

theorem afterNumber_stripAll (k : Nat) (d : Bool) (s : List Char) :
    afterNumber k d (stripAll k d s) = none := by
  cases h : afterNumber k d s with
  | none => rw [stripAll_of_none h, h]
  | some r =>
    have := afterNumber_length h
    rw [stripAll_of_some h]
    exact afterNumber_stripAll k d r
termination_by s.length

theorem stripAll_shaped {k : Nat} {style : Style} {num : List Char} (h : Shaped k style num) :
    stripAll k (style == .dotted) num = [] := by
  have := afterNumber_shaped (x := []) h (by simp)
  rw [List.append_nil, blanksAfter_nil] at this
  rw [stripAll_of_some this, stripAll_nil]

/-- A written number and a space go, and nothing else. -/
theorem stripAll_shaped_space {k : Nat} {style : Style} {num t : List Char}
    (h : Shaped k style num) (ht : ∀ c, t.head? = some c → isBlank c = false) :
    stripAll k (style == .dotted) (num ++ ' ' :: t) = stripAll k (style == .dotted) t := by
  have := afterNumber_shaped (x := ' ' :: t) h (by simp)
  rw [blanksAfter_space ht] at this
  exact stripAll_of_some this

theorem mem_of_head {α} {l : List α} {c : α} (h : l.head? = some c) : c ∈ l := by
  cases l <;> simp_all

theorem digits_suffix {s r : List Char} (h : digits s = some r) : ∃ p, s = p ++ r := by
  unfold digits at h
  split at h
  · simp at h
  · simp only [Option.some.injEq] at h
    subst h
    exact ⟨_, List.takeWhile_append_dropWhile.symm⟩

theorem numParts_suffix : ∀ (k : Nat) {s r : List Char}, numParts k s = some r → ∃ p, s = p ++ r
  | 0, s, r, h => by simp only [numParts, Option.some.injEq] at h; exact ⟨[], by simp [h]⟩
  | 1, s, r, h => digits_suffix h
  | k + 2, s, r, h => by
    simp only [numParts] at h
    split at h
    · rename_i r' hd
      obtain ⟨p, rfl⟩ := digits_suffix hd
      obtain ⟨q, rfl⟩ := numParts_suffix (k + 1) h
      exact ⟨p ++ '.' :: q, by simp⟩
    · simp at h

theorem blanksAfter_cons_blank {c : Char} {x : List Char} (hc : isBlank c = true) :
    blanksAfter (c :: x) = some ((c :: x).dropWhile isBlank) := by
  simp [blanksAfter, hc]

theorem blanksAfter_cons_nonblank {c : Char} {x : List Char} (hc : isBlank c = false) :
    blanksAfter (c :: x) = if (c == '\n' || c == '\r') = true then some (c :: x) else none := by
  simp [blanksAfter, hc]

theorem blanksAfter_suffix {r r2 : List Char} (h : blanksAfter r = some r2) :
    (∃ p, r = p ++ r2) ∧ ∀ c, r2.head? = some c → isBlank c = false := by
  cases r with
  | nil => simp [blanksAfter_nil] at h; subst h; simp
  | cons c x =>
    cases hc : isBlank c
    · rw [blanksAfter_cons_nonblank hc] at h
      split at h
      · simp only [Option.some.injEq] at h
        subst h
        exact ⟨⟨[], rfl⟩, fun d hd => by simp at hd; subst hd; exact hc⟩
      · simp at h
    · rw [blanksAfter_cons_blank hc] at h
      simp only [Option.some.injEq] at h
      subst h
      exact ⟨⟨_, List.takeWhile_append_dropWhile.symm⟩, fun d hd => head_dropWhile hd⟩

theorem afterNumber_suffix {k : Nat} {d : Bool} {s r : List Char}
    (h : afterNumber k d s = some r) :
    (∃ p, s = p ++ r) ∧ ∀ c, r.head? = some c → isBlank c = false := by
  unfold afterNumber at h
  split at h
  · simp at h
  · rename_i r0 h0
    obtain ⟨p, rfl⟩ := numParts_suffix (k + 1) h0
    split at h
    · split at h
      · rename_i r' _
        obtain ⟨⟨q, rfl⟩, hh⟩ := blanksAfter_suffix h
        exact ⟨⟨p ++ '.' :: q, by simp⟩, hh⟩
      · simp at h
    · obtain ⟨⟨q, rfl⟩, hh⟩ := blanksAfter_suffix h
      exact ⟨⟨p ++ q, by simp⟩, hh⟩

theorem stripAll_suffix (k : Nat) (d : Bool) (s : List Char) : ∃ p, s = p ++ stripAll k d s := by
  cases h : afterNumber k d s with
  | none => exact ⟨[], by rw [stripAll_of_none h]; rfl⟩
  | some r =>
    have := afterNumber_length h
    obtain ⟨⟨p, hp⟩, -⟩ := afterNumber_suffix h
    obtain ⟨q, hq⟩ := stripAll_suffix k d r
    refine ⟨p ++ q, ?_⟩
    rw [stripAll_of_some h, hp, List.append_assoc, ← hq]
termination_by s.length

theorem stripAll_head (k : Nat) (d : Bool) (s : List Char) (hnb : NoBreak s) (hs : HeadOk s) :
    HeadOk (stripAll k d s) := by
  cases h : afterNumber k d s with
  | none => rw [stripAll_of_none h]; exact hs
  | some r =>
    have := afterNumber_length h
    obtain ⟨⟨p, hp⟩, hh⟩ := afterNumber_suffix h
    rw [stripAll_of_some h]
    have hnb' : NoBreak r := by rw [hp] at hnb; exact hnb.suffix
    apply stripAll_head k d r hnb'
    intro c hc
    have hb := hh c hc
    rw [isBlank_of_noBreak (hnb' c (mem_of_head hc))] at hb
    exact hb
termination_by s.length

theorem digits_append {s r w : List Char} (h : digits s = some r)
    (hw : ∀ c, w.head? = some c → c.isDigit = false) : digits (s ++ w) = some (r ++ w) := by
  unfold digits at h ⊢
  split at h
  · simp at h
  · rename_i hne
    simp only [Option.some.injEq] at h
    subst h
    have hdw : (s ++ w).dropWhile Char.isDigit = s.dropWhile Char.isDigit ++ w := by
      rw [List.dropWhile_append]
      split
      · rename_i he
        simp only [List.isEmpty_iff] at he
        rw [he]
        cases w with
        | nil => rfl
        | cons c w => simp [dropWhile_of_head (hw c rfl)]
      · rfl
    have htw : (s ++ w).takeWhile Char.isDigit ≠ [] := by
      rw [List.takeWhile_append]
      split
      · intro e
        simp only [List.append_eq_nil_iff] at e
        rw [e.1] at hne
        simp at hne
      · exact hne
    simp [htw, hdw]

theorem numParts_append : ∀ (k : Nat) {s r w : List Char}, numParts (k + 1) s = some r →
    (∀ c, w.head? = some c → c.isDigit = false) → numParts (k + 1) (s ++ w) = some (r ++ w)
  | 0, s, r, w, h, hw => digits_append h hw
  | k + 1, s, r, w, h, hw => by
    simp only [numParts] at h ⊢
    split at h
    · rename_i r' hd
      rw [digits_append hd hw]
      simp only [List.cons_append]
      exact numParts_append k h hw
    · simp at h

theorem blanksAfter_append {r w : List Char} (h : blanksAfter r ≠ none)
    (hw : ∀ c ∈ w, isBlank c = true) : blanksAfter (r ++ w) ≠ none := by
  cases r with
  | nil =>
    cases w with
    | nil => simp [blanksAfter_nil]
    | cons c w => simp [blanksAfter_cons_blank (hw c (by simp))]
  | cons c x =>
    cases hc : isBlank c
    · rw [blanksAfter_cons_nonblank hc] at h
      simp only [List.cons_append]
      rw [blanksAfter_cons_nonblank hc]
      split at h <;> simp_all
    · simp [blanksAfter_cons_blank hc]

theorem afterNumber_append {k : Nat} {d : Bool} {s w : List Char}
    (h : afterNumber k d s ≠ none) (hw : ∀ c ∈ w, isBlank c = true) :
    afterNumber k d (s ++ w) ≠ none := by
  have hwd : ∀ c, w.head? = some c → c.isDigit = false := by
    intro c hc
    have := hw c (mem_of_head hc)
    cases hd : c.isDigit
    · rfl
    · have := isWs_digit hd
      simp_all [isBlank]
  unfold afterNumber at h ⊢
  split at h
  · simp at h
  · rename_i r0 h0
    rw [numParts_append k h0 hwd]
    cases d with
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte] at h ⊢
      exact blanksAfter_append h hw
    | true =>
      simp only [↓reduceIte] at h ⊢
      split at h
      · rename_i r' _
        simp only [List.cons_append]
        exact blanksAfter_append h hw
      · simp at h

/-- Trailing blanks do not make a section number. -/
theorem afterNumber_trimEnd {k : Nat} {d : Bool} {t : List Char} (hnb : NoBreak t)
    (h : afterNumber k d t = none) : afterNumber k d (trimEnd t) = none := by
  cases h' : afterNumber k d (trimEnd t) with
  | none => rfl
  | some r =>
    have := afterNumber_append (k := k) (d := d) (s := trimEnd t) (w := wsSuffix t) (by simp [h']) (fun c hc => by
      have hws := allWs_wsSuffix t c hc
      have hmem : c ∈ t := by rw [← trimEnd_append_wsSuffix t]; simp [hc]
      rw [isBlank_of_noBreak (hnb c hmem)]
      exact hws)
    rw [trimEnd_append_wsSuffix] at this
    exact absurd h this

theorem stripAll_trimEnd {k : Nat} {d : Bool} {t : List Char} (hnb : NoBreak t)
    (h : afterNumber k d t = none) : stripAll k d (trimEnd t) = trimEnd t :=
  stripAll_of_none (afterNumber_trimEnd hnb h)

/-! ## Heading lines -/

theorem split_some {ℓ : Nat} {L H R : List Char} (h : split ℓ L = some (H, R)) :
    2 ≤ ℓ ∧ ℓ ≤ 6 ∧ ∃ b, H = List.replicate ℓ '#' ++ b ∧ b ≠ [] ∧ AllWs b ∧ L = H ++ R ∧
      HeadOk R := by
  simp only [split] at h
  split at h
  · simp at h
  · rename_i hc
    simp only [Option.some.injEq, Prod.mk.injEq] at h
    obtain ⟨rfl, rfl⟩ := h
    simp only [Bool.or_eq_true, decide_eq_true_eq, bne_iff_ne, ne_eq, not_or, Nat.not_lt,
      Decidable.not_not] at hc
    obtain ⟨⟨⟨h2, h6⟩, hlen⟩, hbl⟩ := hc
    refine ⟨h2, h6, _, ?_, hbl, fun c hc => mem_takeWhile hc, ?_, fun c hc => head_dropWhile hc⟩
    · congr 1
      apply List.eq_replicate_iff.mpr
      refine ⟨by simpa using hlen, fun b hb => ?_⟩
      have := mem_takeWhile hb
      simpa using this
    · simp only [List.append_assoc, List.takeWhile_append_dropWhile]

theorem not_hash_of_ws {c : Char} (h : isWs c = true) : (c == '#') = false := by
  cases hc : c == '#'
  · rfl
  · simp at hc; subst hc; simp [isWs] at h

theorem split_append {ℓ : Nat} {b X : List Char} (h2 : 2 ≤ ℓ) (h6 : ℓ ≤ 6) (hb : b ≠ [])
    (hbw : AllWs b) (hX : HeadOk X) (hXne : X ≠ []) :
    split ℓ (List.replicate ℓ '#' ++ b ++ X) = some (List.replicate ℓ '#' ++ b, X) := by
  obtain ⟨c0, b', rfl⟩ : ∃ c0 b', b = c0 :: b' := by
    cases b with
    | nil => exact absurd rfl hb
    | cons c0 b' => exact ⟨c0, b', rfl⟩
  obtain ⟨x, X', rfl⟩ : ∃ x X', X = x :: X' := by
    cases X with
    | nil => exact absurd rfl hXne
    | cons x X' => exact ⟨x, X', rfl⟩
  have hc0 : isWs c0 = true := hbw c0 (by simp)
  have hx : isWs x = false := hX x rfl
  have hrep : ∀ c ∈ List.replicate ℓ '#', (c == '#') = true := by simp
  have ht : (List.replicate ℓ '#' ++ (c0 :: b') ++ x :: X').takeWhile (· == '#') =
      List.replicate ℓ '#' := by
    rw [List.append_assoc, takeWhile_append_of_all hrep, List.cons_append,
      takeWhile_of_head (p := fun c => c == '#') (not_hash_of_ws hc0), List.append_nil]
  have hd : (List.replicate ℓ '#' ++ (c0 :: b') ++ x :: X').dropWhile (· == '#') =
      c0 :: b' ++ x :: X' := by
    rw [List.append_assoc, dropWhile_append_of_all hrep, List.cons_append,
      dropWhile_of_head (p := fun c => c == '#') (not_hash_of_ws hc0)]
  have ht2 : (c0 :: b' ++ x :: X').takeWhile isWs = c0 :: b' := by
    rw [takeWhile_append_of_all hbw, takeWhile_of_head hx, List.append_nil]
  have hd2 : (c0 :: b' ++ x :: X').dropWhile isWs = x :: X' := by
    rw [dropWhile_append_of_all hbw, dropWhile_of_head hx]
  unfold split
  simp only [ht, hd, ht2, hd2, List.length_replicate]
  have : ¬ (ℓ < 2 ∨ 6 < ℓ) := by omega
  simp [this]

theorem trimEnd_head {ℓ : Nat} {b : List Char} (hbw : AllWs b) :
    trimEnd (List.replicate ℓ '#' ++ b) = List.replicate ℓ '#' := by
  rw [trimEnd_append_ws hbw]
  exact trimEnd_of_all fun c hc => by simp at hc; rw [hc.2]; decide

theorem split_hashes (ℓ : Nat) : split ℓ (List.replicate ℓ '#') = none := by
  have ht : (List.replicate ℓ '#').takeWhile (· == '#') = List.replicate ℓ '#' := by simp
  have hd : (List.replicate ℓ '#').dropWhile (· == '#') = [] := by simp
  simp [split, ht, hd]

/-! ## Titles and anchors -/

/-- What the title and the anchor of a heading's text are like. -/
theorem title_facts {ℓ : Nat} {style : Style} {R : List Char} (hnb : NoBreak R)
    (hR : HeadOk R) :
    HeadOk (title ℓ style R) ∧ NoBreak (title ℓ style R) ∧
      afterNumber (ℓ - 2) (style == .dotted) (title ℓ style R) = none ∧
      ((anchor R = [] ∧ anchorPre (trimEnd (title ℓ style R)) = none) ∨
       (∃ b id w, AllWs b ∧ IdOk id ∧ AllWs w ∧ anchor R = b ++ (core id ++ w) ∧
         (title ℓ style R ≠ [] → trimEnd (title ℓ style R) = title ℓ style R))) := by
  unfold title
  generalize hk : ℓ - 2 = k
  generalize hd : (style == .dotted) = d
  rcases splitAnchor_cases R with ⟨hA, hT, hna⟩ | ⟨b, id, w, hb, hid, hw, hA, hRe, htt⟩
  · rw [hT]
    obtain ⟨p, hp⟩ := stripAll_suffix k d R
    have hnbt : NoBreak (stripAll k d R) := by rw [hp] at hnb; exact hnb.suffix
    refine ⟨stripAll_head k d R hnb hR, hnbt, afterNumber_stripAll k d R, Or.inl ⟨hA, ?_⟩⟩
    rw [hp] at hna
    exact noAnchor_suffix hna
  · generalize hT0 : (splitAnchor R).1 = T0 at hRe htt
    rw [hA] at hRe
    have hnb0 : NoBreak T0 := by rw [hRe] at hnb; exact hnb.prefix
    have hh0 : HeadOk T0 := by
      intro c hc
      apply hR c
      rw [hRe]
      cases T0 <;> simp_all
    obtain ⟨p, hp⟩ := stripAll_suffix k d T0
    have hnbt : NoBreak (stripAll k d T0) := by rw [hp] at hnb0; exact hnb0.suffix
    have hht := stripAll_head k d T0 hnb0 hh0
    refine ⟨hht, hnbt, afterNumber_stripAll k d T0, Or.inr ⟨b, id, w, hb, hid, hw, hA, ?_⟩⟩
    intro hne
    obtain ⟨c, t', hct⟩ : ∃ c t', stripAll k d T0 = c :: t' := by
      cases h : stripAll k d T0 with
      | nil => exact absurd h hne
      | cons c t' => exact ⟨c, t', rfl⟩
    have hne' : trimEnd (stripAll k d T0) ≠ [] := by
      rw [hct]; exact trimEnd_cons_ne (hht c (by simp [hct]))
    have := htt
    rw [hp, trimEnd_append_of_ne hne'] at this
    exact List.append_cancel_left this

/-- Two title-anchor pairs that write the same lines without a number. -/
def EquivS (t a t' a' : List Char) : Prop :=
  (t' = [] ↔ t = []) ∧ (t ≠ [] → ∀ y, trimEnd (y ++ (t' ++ a')) = trimEnd (y ++ (t ++ a))) ∧
    (∀ y, trimEnd (y ++ trimStart a') = trimEnd (y ++ trimStart a))

/-- Two title-anchor pairs that write the same lines, with or without a number. -/
def EquivN (t a t' a' : List Char) : Prop :=
  (t' = [] ↔ t = []) ∧ (∀ y, trimEnd (y ++ (t' ++ a')) = trimEnd (y ++ (t ++ a))) ∧
    (∀ y, trimEnd (y ++ trimStart a') = trimEnd (y ++ trimStart a))

theorem EquivN.toS {t a t' a' : List Char} (h : EquivN t a t' a') : EquivS t a t' a' :=
  ⟨h.1, fun _ => h.2.1, h.2.2⟩

theorem numberedOf_equiv {num head t a t' a' : List Char} (h : EquivN t a t' a') :
    numberedOf num head t' a' = numberedOf num head t a := by
  unfold numberedOf
  by_cases ht : t = []
  · have ht' : t' = [] := h.1.mpr ht
    have := h.2.1 (head ++ num)
    simp only [ht, ht', List.nil_append, ↓reduceIte] at this ⊢
    simpa using this
  · have ht' : t' ≠ [] := fun e => ht (h.1.mp e)
    have := h.2.1 (head ++ num ++ [' '])
    simp only [ht, ht', ↓reduceIte]
    simpa using this

theorem strippedOf_equiv {head t a t' a' : List Char} (h : EquivS t a t' a') :
    strippedOf head t' a' = strippedOf head t a := by
  unfold strippedOf
  by_cases ht : t = []
  · have ht' : t' = [] := h.1.mpr ht
    simp only [ht, ht', ↓reduceIte]
    exact h.2.2 head
  · have ht' : t' ≠ [] := fun e => ht (h.1.mp e)
    have := h.2.1 ht head
    simp only [ht, ht', ↓reduceIte]
    simpa using this

theorem trimStart_core_append (id w : List Char) : trimStart (core id ++ w) = core id ++ w := by
  simp only [trimStart, core, List.cons_append]
  exact dropWhile_of_head (by decide)

theorem trimStart_anchor {b id w : List Char} (hb : AllWs b) :
    trimStart (b ++ (core id ++ w)) = core id ++ w := by
  simp only [trimStart]
  rw [dropWhile_append_of_all hb]
  exact trimStart_core_append id w

theorem trimEnd_core {u id w : List Char} (hw : AllWs w) :
    trimEnd (u ++ (core id ++ w)) = u ++ core id := by
  rw [← List.append_assoc, trimEnd_append_ws hw]
  rw [show u ++ core id = (u ++ '{' :: '#' :: id) ++ ['}'] by simp [core]]
  exact trimEnd_snoc (by decide)

theorem equiv_anchor (t : List Char) {b id w : List Char} (hb : AllWs b) (hw : AllWs w) :
    EquivN t (b ++ (core id ++ w)) t (b ++ (core id ++ [])) := by
  refine ⟨Iff.rfl, fun y => ?_, fun y => ?_⟩
  · rw [show y ++ (t ++ (b ++ (core id ++ w))) = (y ++ t ++ b) ++ (core id ++ w) by simp,
      trimEnd_core hw]
    rw [show y ++ (t ++ (b ++ (core id ++ []))) = (y ++ t ++ b) ++ (core id ++ []) by simp,
      trimEnd_core (by simp [AllWs])]
  · rw [trimStart_anchor hb, trimStart_anchor hb, trimEnd_core hw, trimEnd_core (by simp [AllWs])]

theorem equiv_trimEnd {t : List Char} (ht : HeadOk t) (hne : t ≠ []) :
    EquivN t [] (trimEnd t) [] := by
  obtain ⟨c, t', rfl⟩ : ∃ c t', t = c :: t' := by
    cases t with
    | nil => exact absurd rfl hne
    | cons c t' => exact ⟨c, t', rfl⟩
  refine ⟨⟨fun e => absurd e (trimEnd_cons_ne (ht c rfl)), fun e => absurd e hne⟩,
    fun y => ?_, fun y => rfl⟩
  simp only [List.append_nil]
  exact trimEnd_append_trimEnd y _

/-- The first character of `trimEnd t` is the first character of `t`. -/
theorem trimEnd_headOk {t : List Char} (ht : HeadOk t) : HeadOk (trimEnd t) := by
  intro c hc
  apply ht c
  have := trimEnd_append_wsSuffix t
  cases h : trimEnd t with
  | nil => simp [h] at hc
  | cons d r =>
    rw [h] at hc this
    simp at hc
    subst hc
    rw [← this]
    rfl

theorem headOk_blank {t : List Char} (ht : HeadOk t) :
    ∀ c, t.head? = some c → isBlank c = false := by
  intro c hc
  simp [isBlank, ht c hc]

/-! ## Reading a written line -/

theorem headOk_cons {c : Char} {r : List Char} (hc : isWs c = false) : HeadOk (c :: r) := by
  intro d hd
  simp at hd
  rw [← hd]
  exact hc

/-- A line written with a number reads back as the same title and anchor. -/
theorem reparse_numbered {ℓ : Nat} {style : Style} {L H R num : List Char}
    (hs : split ℓ L = some (H, R)) (hnb : NoBreak L) (hnum : Shaped (ℓ - 2) style num) :
    ∃ R', split ℓ (numberedOf num H (title ℓ style R) (anchor R)) = some (H, R') ∧
      EquivN (title ℓ style R) (anchor R) (title ℓ style R') (anchor R') := by
  obtain ⟨h2, h6, b, rfl, hb, hbw, hL, hR⟩ := split_some hs
  have hnbR : NoBreak R := by rw [hL] at hnb; exact hnb.suffix
  obtain ⟨htH, htnb, htnum, hcase⟩ := title_facts (ℓ := ℓ) (style := style) hnbR hR
  generalize title ℓ style R = t at htH htnb htnum hcase ⊢
  generalize anchor R = A at hcase ⊢
  obtain ⟨c0, num', hnc, hc0⟩ := shaped_head hnum
  have hnumH : HeadOk num := by rw [hnc]; exact headOk_cons hc0
  have hnumne : num ≠ [] := by rw [hnc]; simp
  have hspl : ∀ X, HeadOk X → X ≠ [] →
      split ℓ (List.replicate ℓ '#' ++ b ++ X) = some (List.replicate ℓ '#' ++ b, X) :=
    fun X hX hXne => split_append h2 h6 hb hbw hX hXne
  have hX : ∀ x, HeadOk (num ++ x) := fun x => by rw [hnc]; exact headOk_cons hc0
  have hXne : ∀ x, num ++ x ≠ [] := fun x => by simp [hnumne]
  have hk : title ℓ style = title ℓ style := rfl
  rcases hcase with ⟨rfl, hna⟩ | ⟨b', id, w, hb', hid, hw, rfl, htt⟩
  · by_cases ht : t = []
    · -- no title, no anchor
      subst ht
      refine ⟨num, ?_, ?_⟩
      · unfold numberedOf
        simp only [↓reduceIte, List.append_nil]
        rw [trimEnd_append_of_ne (by rw [trimEnd_shaped hnum]; exact hnumne), trimEnd_shaped hnum]
        exact hspl num hnumH hnumne
      · have hsplit : splitAnchor num = (num, []) :=
          splitAnchor_none (by rw [trimEnd_shaped hnum]; exact anchorPre_shaped hnum)
        have h1 : title ℓ style num = [] := by
          simp only [title, hsplit]
          exact stripAll_shaped hnum
        have h2 : anchor num = [] := by simp [anchor, hsplit]
        rw [h1, h2]
        exact ⟨Iff.rfl, fun _ => rfl, fun _ => rfl⟩
    · -- a title, no anchor
      have htrim : trimEnd t ≠ [] := by
        obtain ⟨c, t', rfl⟩ : ∃ c t', t = c :: t' := by
          cases t with
          | nil => exact absurd rfl ht
          | cons c t' => exact ⟨c, t', rfl⟩
        exact trimEnd_cons_ne (htH c rfl)
      refine ⟨num ++ ' ' :: trimEnd t, ?_, ?_⟩
      · unfold numberedOf
        simp only [ht, ↓reduceIte, List.append_nil]
        rw [show List.replicate ℓ '#' ++ b ++ num ++ ' ' :: t =
            (List.replicate ℓ '#' ++ b ++ num ++ [' ']) ++ t by simp,
          trimEnd_append_of_ne htrim,
          show List.replicate ℓ '#' ++ b ++ num ++ [' '] ++ trimEnd t =
            List.replicate ℓ '#' ++ b ++ (num ++ ' ' :: trimEnd t) by simp]
        exact hspl _ (hX _) (hXne _)
      · have hR' : trimEnd (num ++ ' ' :: trimEnd t) = num ++ ' ' :: trimEnd t := by
          rw [show num ++ ' ' :: trimEnd t = (num ++ [' ']) ++ trimEnd t by simp,
            trimEnd_append_of_ne (by rw [trimEnd_trimEnd]; exact htrim), trimEnd_trimEnd]
        have hsplit : splitAnchor (num ++ ' ' :: trimEnd t) = (num ++ ' ' :: trimEnd t, []) :=
          splitAnchor_none (by rw [hR']; exact anchorPre_space hna)
        have h1 : title ℓ style (num ++ ' ' :: trimEnd t) = trimEnd t := by
          simp only [title, hsplit]
          rw [stripAll_shaped_space hnum (headOk_blank (trimEnd_headOk htH))]
          exact stripAll_trimEnd htnb htnum
        have h2 : anchor (num ++ ' ' :: trimEnd t) = [] := by simp [anchor, hsplit]
        rw [h1, h2]
        exact equiv_trimEnd htH ht
  · have hsplit : ∀ u, trimEnd u = u →
        splitAnchor (u ++ (b' ++ (core id ++ []))) = (u, b' ++ (core id ++ [])) :=
      fun u hu => splitAnchor_of hu hb' hid (by simp [AllWs])
    by_cases ht : t = []
    · -- an anchor, no title
      subst ht
      refine ⟨num ++ (b' ++ (core id ++ [])), ?_, ?_⟩
      · unfold numberedOf
        simp only [↓reduceIte]
        rw [show List.replicate ℓ '#' ++ b ++ num ++ (b' ++ (core id ++ w)) =
            (List.replicate ℓ '#' ++ b ++ num ++ b') ++ (core id ++ w) by simp,
          trimEnd_core hw,
          show List.replicate ℓ '#' ++ b ++ num ++ b' ++ core id =
            List.replicate ℓ '#' ++ b ++ (num ++ (b' ++ (core id ++ []))) by simp]
        exact hspl _ (hX _) (hXne _)
      · have h1 : title ℓ style (num ++ (b' ++ (core id ++ []))) = [] := by
          simp only [title, hsplit num (trimEnd_shaped hnum)]
          exact stripAll_shaped hnum
        have h2 : anchor (num ++ (b' ++ (core id ++ []))) = b' ++ (core id ++ []) := by
          simp only [anchor, hsplit num (trimEnd_shaped hnum)]
        rw [h1, h2]
        exact equiv_anchor [] hb' hw
    · -- a title and an anchor
      have htt' := htt ht
      have hu : trimEnd (num ++ ' ' :: t) = num ++ ' ' :: t := by
        rw [show num ++ ' ' :: t = (num ++ [' ']) ++ t by simp,
          trimEnd_append_of_ne (by rw [htt']; exact ht), htt']
      refine ⟨(num ++ ' ' :: t) ++ (b' ++ (core id ++ [])), ?_, ?_⟩
      · unfold numberedOf
        simp only [ht, ↓reduceIte]
        rw [show List.replicate ℓ '#' ++ b ++ num ++ ' ' :: (t ++ (b' ++ (core id ++ w))) =
            (List.replicate ℓ '#' ++ b ++ num ++ ' ' :: (t ++ b')) ++ (core id ++ w) by simp,
          trimEnd_core hw,
          show List.replicate ℓ '#' ++ b ++ num ++ ' ' :: (t ++ b') ++ core id =
            List.replicate ℓ '#' ++ b ++ ((num ++ ' ' :: t) ++ (b' ++ (core id ++ []))) by simp]
        exact hspl _ (by rw [List.append_assoc]; exact hX _) (by simp [hnumne])
      · have h1 : title ℓ style ((num ++ ' ' :: t) ++ (b' ++ (core id ++ []))) = t := by
          simp only [title, hsplit _ hu]
          rw [stripAll_shaped_space hnum (headOk_blank htH)]
          exact stripAll_of_none htnum
        have h2 : anchor ((num ++ ' ' :: t) ++ (b' ++ (core id ++ []))) =
            b' ++ (core id ++ []) := by
          simp only [anchor, hsplit _ hu]
        rw [h1, h2]
        exact equiv_anchor t hb' hw

theorem headOk_append {t x : List Char} (ht : HeadOk t) (hne : t ≠ []) : HeadOk (t ++ x) := by
  obtain ⟨c, t', rfl⟩ : ∃ c t', t = c :: t' := by
    cases t with
    | nil => exact absurd rfl hne
    | cons c t' => exact ⟨c, t', rfl⟩
  exact headOk_cons (ht c rfl)

/-- A line written without a number is not a heading line any more (`##` alone)
or reads back as the same title and anchor. -/
theorem reparse_stripped {ℓ : Nat} {style : Style} {L H R : List Char}
    (hs : split ℓ L = some (H, R)) (hnb : NoBreak L) :
    split ℓ (strippedOf H (title ℓ style R) (anchor R)) = none ∨
    ∃ R', split ℓ (strippedOf H (title ℓ style R) (anchor R)) = some (H, R') ∧
      EquivS (title ℓ style R) (anchor R) (title ℓ style R') (anchor R') := by
  obtain ⟨h2, h6, b, rfl, hb, hbw, hL, hR⟩ := split_some hs
  have hnbR : NoBreak R := by rw [hL] at hnb; exact hnb.suffix
  obtain ⟨htH, htnb, htnum, hcase⟩ := title_facts (ℓ := ℓ) (style := style) hnbR hR
  generalize title ℓ style R = t at htH htnb htnum hcase ⊢
  generalize anchor R = A at hcase ⊢
  have hspl : ∀ X, HeadOk X → X ≠ [] →
      split ℓ (List.replicate ℓ '#' ++ b ++ X) = some (List.replicate ℓ '#' ++ b, X) :=
    fun X hX hXne => split_append h2 h6 hb hbw hX hXne
  rcases hcase with ⟨rfl, hna⟩ | ⟨b', id, w, hb', hid, hw, rfl, htt⟩
  · by_cases ht : t = []
    · left
      subst ht
      simp only [strippedOf, ↓reduceIte, trimStart, List.dropWhile_nil, List.append_nil]
      rw [trimEnd_head hbw]
      exact split_hashes ℓ
    · right
      have htrim : trimEnd t ≠ [] := by
        obtain ⟨c, t', rfl⟩ : ∃ c t', t = c :: t' := by
          cases t with
          | nil => exact absurd rfl ht
          | cons c t' => exact ⟨c, t', rfl⟩
        exact trimEnd_cons_ne (htH c rfl)
      refine ⟨trimEnd t, ?_, ?_⟩
      · simp only [strippedOf, ht, ↓reduceIte, List.append_nil]
        rw [trimEnd_append_of_ne htrim]
        exact hspl _ (trimEnd_headOk htH) htrim
      · have hsplit : splitAnchor (trimEnd t) = (trimEnd t, []) :=
          splitAnchor_none (by rw [trimEnd_trimEnd]; exact hna)
        have h1 : title ℓ style (trimEnd t) = trimEnd t := by
          simp only [title, hsplit]
          exact stripAll_trimEnd htnb htnum
        have h2 : anchor (trimEnd t) = [] := by simp [anchor, hsplit]
        rw [h1, h2]
        exact (equiv_trimEnd htH ht).toS
  · right
    by_cases ht : t = []
    · subst ht
      have hsplit : splitAnchor ([] ++ ([] ++ (core id ++ []))) = ([], [] ++ (core id ++ [])) :=
        splitAnchor_of rfl (by simp [AllWs]) hid (by simp [AllWs])
      refine ⟨[] ++ ([] ++ (core id ++ [])), ?_, ?_⟩
      · simp only [strippedOf, ↓reduceIte]
        rw [trimStart_anchor hb', trimEnd_core hw]
        simp only [List.nil_append, List.append_nil]
        exact hspl _ (by simp [core, HeadOk]; decide) (by simp [core])
      · have h1 : title ℓ style ([] ++ ([] ++ (core id ++ []))) = [] := by
          simp only [title, hsplit]
          exact stripAll_nil _ _
        have h2 : anchor ([] ++ ([] ++ (core id ++ []))) = [] ++ (core id ++ []) := by
          simp only [anchor, hsplit]
        rw [h1, h2]
        refine ⟨Iff.rfl, fun h => absurd rfl h, fun y => ?_⟩
        rw [List.nil_append, trimStart_core_append, trimStart_anchor hb', trimEnd_core hw,
          trimEnd_core (by simp [AllWs])]
    · have htt' := htt ht
      have hsplit : splitAnchor (t ++ (b' ++ (core id ++ []))) = (t, b' ++ (core id ++ [])) :=
        splitAnchor_of htt' hb' hid (by simp [AllWs])
      refine ⟨t ++ (b' ++ (core id ++ [])), ?_, ?_⟩
      · simp only [strippedOf, ht, ↓reduceIte]
        rw [show List.replicate ℓ '#' ++ b ++ t ++ (b' ++ (core id ++ w)) =
            (List.replicate ℓ '#' ++ b ++ t ++ b') ++ (core id ++ w) by simp,
          trimEnd_core hw,
          show List.replicate ℓ '#' ++ b ++ t ++ b' ++ core id =
            List.replicate ℓ '#' ++ b ++ (t ++ (b' ++ (core id ++ []))) by simp]
        exact hspl _ (headOk_append htH ht) (by simp [ht])
      · have h1 : title ℓ style (t ++ (b' ++ (core id ++ []))) = t := by
          simp only [title, hsplit]
          exact stripAll_of_none htnum
        have h2 : anchor (t ++ (b' ++ (core id ++ []))) = b' ++ (core id ++ []) := by
          simp only [anchor, hsplit]
        rw [h1, h2]
        exact (equiv_anchor t hb' hw).toS

/-! ## Formatting twice -/

theorem length_out (mode : Mode) (depth : Nat) (style : Style) (c : List Nat) (level : Nat)
    (line : List Char) : (out mode depth style c level line).2.length = c.length := by
  unfold out
  split
  · rfl
  · split <;> simp

theorem outs_cons (mode : Mode) (depth : Nat) (style : Style) (c : List Nat) (level : Nat)
    (line : List Char) (hs : List (Nat × List Char)) :
    outs mode depth style c ((level, line) :: hs) =
      (level, (out mode depth style c level line).1) ::
        outs mode depth style (out mode depth style c level line).2 hs := rfl

theorem shaped_out {c : List Nat} {ℓ : Nat} {style : Style} (hc : c.length = levels)
    (h2 : 2 ≤ ℓ) (h6 : ℓ ≤ 6) :
    Shaped (ℓ - 2) style (numberText ((step c ℓ).take (ℓ - 1)) style) :=
  ⟨_, by simp [hc, levels]; omega, rfl⟩

/-- When a second pass may follow a first one on a heading of level `ℓ`: the
first leaves it alone, or numbers it and the second does not leave it alone, or
both strip its number. -/
def Compatible (m1 m2 : Mode) (d ℓ : Nat) : Prop :=
  action m1 d ℓ = .keep ∨ (action m1 d ℓ = .number ∧ action m2 d ℓ ≠ .keep) ∨
    (action m1 d ℓ = .strip ∧ action m2 d ℓ = .strip)

/-- A second pass over one heading line rewritten by a first pass: the same as
the second pass over the original line. -/
theorem out_out {m1 m2 : Mode} {d : Nat} {style : Style} {c1 c2 : List Nat} {ℓ : Nat}
    {L : List Char} (hnb : NoBreak L) (hc1 : c1.length = levels) (hm : Compatible m1 m2 d ℓ) :
    out m2 d style c2 ℓ (out m1 d style c1 ℓ L).1 = out m2 d style c2 ℓ L := by
  cases hs : split ℓ L with
  | none => simp [out, hs]
  | some HR =>
    obtain ⟨H, R⟩ := HR
    obtain ⟨h2, h6, -⟩ := split_some hs
    rcases hm with hk | ⟨hn, hk2⟩ | ⟨hs1, hs2⟩
    · simp [out, hs, hk]
    · obtain ⟨R', hs', heq⟩ := reparse_numbered (style := style) hs hnb
        (shaped_out (style := style) hc1 h2 h6)
      have e1 : (out m1 d style c1 ℓ L).1 = numberedOf (numberText ((step c1 ℓ).take (ℓ - 1)) style)
          H (title ℓ style R) (anchor R) := by
        simp [out, hs, hn]
      rw [e1]
      cases hm2 : action m2 d ℓ with
      | keep => exact absurd hm2 hk2
      | number =>
        simp only [out, hs, hs', hm2]
        rw [numberedOf_equiv heq]
      | strip =>
        simp only [out, hs, hs', hm2]
        rw [strippedOf_equiv heq.toS]
    · have e1 : (out m1 d style c1 ℓ L).1 = strippedOf H (title ℓ style R) (anchor R) := by
        simp [out, hs, hs1]
      rw [e1]
      rcases reparse_stripped (style := style) hs hnb with hn | ⟨R', hs', heq⟩
      · simp only [out, hn, hs, hs2]
      · simp only [out, hs, hs', hs2]
        rw [strippedOf_equiv heq]

theorem outs_outs {m1 m2 : Mode} {d : Nat} {style : Style} (hm : ∀ ℓ, Compatible m1 m2 d ℓ) :
    ∀ (hs : List (Nat × List Char)) (c1 c2 : List Nat), (∀ x ∈ hs, NoBreak x.2) →
      c1.length = levels → outs m2 d style c2 (outs m1 d style c1 hs) = outs m2 d style c2 hs
  | [], _, _, _, _ => rfl
  | (ℓ, L) :: hs, c1, c2, hnb, hc1 => by
    rw [outs_cons, outs_cons, outs_cons]
    rw [out_out (style := style) (c2 := c2) (hnb (ℓ, L) (by simp)) hc1 (hm ℓ)]
    rw [outs_outs hm hs _ _ (fun x hx => hnb x (by simp [hx])) (by rw [length_out, hc1])]

theorem compatible_add_add (d ℓ : Nat) : Compatible .add .add d ℓ := by
  simp only [Compatible, action]
  generalize (if d < 1 then 1 else if d > 5 then 5 else d) = e
  by_cases h : ℓ ≤ e + 1 <;> simp [h]

theorem compatible_update_update (d ℓ : Nat) : Compatible .update .update d ℓ := by
  simp only [Compatible, action]
  generalize (if d < 1 then 1 else if d > 5 then 5 else d) = e
  by_cases h : ℓ ≤ e + 1 <;> simp [h]

theorem compatible_add_remove (d ℓ : Nat) : Compatible .add .remove d ℓ := by
  simp only [Compatible, action]
  generalize (if d < 1 then 1 else if d > 5 then 5 else d) = e
  by_cases h : ℓ ≤ e + 1 <;> simp [h]

theorem compatible_add_update (d ℓ : Nat) : Compatible .add .update d ℓ := by
  simp only [Compatible, action]
  generalize (if d < 1 then 1 else if d > 5 then 5 else d) = e
  by_cases h : ℓ ≤ e + 1 <;> simp [h]

/-- `format --section-numbers add` twice is `format --section-numbers add` once. -/
theorem add_idempotent (d : Nat) (style : Style) (hs : List (Nat × List Char))
    (h : ∀ x ∈ hs, NoBreak x.2) :
    apply .add d style (apply .add d style hs) = apply .add d style hs :=
  outs_outs (compatible_add_add d) hs zero zero h (by simp [zero])

/-- `format --section-numbers update` twice is `format --section-numbers update` once. -/
theorem update_idempotent (d : Nat) (style : Style) (hs : List (Nat × List Char))
    (h : ∀ x ∈ hs, NoBreak x.2) :
    apply .update d style (apply .update d style hs) = apply .update d style hs :=
  outs_outs (compatible_update_update d) hs zero zero h (by simp [zero])

/-- Removing the numbers after adding them is removing them. -/
theorem remove_add (d : Nat) (style : Style) (hs : List (Nat × List Char))
    (h : ∀ x ∈ hs, NoBreak x.2) :
    apply .remove d style (apply .add d style hs) = apply .remove d style hs :=
  outs_outs (compatible_add_remove d) hs zero zero h (by simp [zero])

/-- Updating the numbers after adding them is updating them. -/
theorem update_add (d : Nat) (style : Style) (hs : List (Nat × List Char))
    (h : ∀ x ∈ hs, NoBreak x.2) :
    apply .update d style (apply .add d style hs) = apply .update d style hs :=
  outs_outs (compatible_add_update d) hs zero zero h (by simp [zero])

end Puzzle.Headings
