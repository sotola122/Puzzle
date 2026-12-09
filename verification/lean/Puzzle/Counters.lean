/-!
# Section-number counters

The model of `puzzle_fmt::numbering::advance`. `Puzzle.Linkage` proves that the
Rust function, translated by Aeneas, computes `step`.

Main results, for headings of levels 2-6 numbered from the start of a document:

* `numbers_getElem`: part `i` of the number of a heading counts the headings of
  level `i + 2` since the last heading shallower than level `i + 2`.
* `numbers_pairwise_lt`: the numbers increase strictly in lexicographic order.
* `numbers_nodup`: no number is given twice.
-/

namespace Puzzle.Counters

/-- Number of counted levels: H2 to H6. -/
def levels : Nat := 5

/-- Counters before the first heading. -/
def zero : List Nat := List.replicate levels 0

/-- Counts a heading of `level` (2-6): the counter of its level goes up by one
and the deeper counters restart at 0. -/
def step (c : List Nat) (level : Nat) : List Nat :=
  c.mapIdx fun j x => if j < level - 2 then x else if j = level - 2 then x + 1 else 0

/-- The number of a heading of `level` after `step`. -/
def number (c : List Nat) (level : Nat) : List Nat := (step c level).take (level - 1)

/-- The numbers of a sequence of numbered headings, given by their levels. -/
def numbers : List Nat → List Nat → List (List Nat)
  | _, [] => []
  | c, l :: ls => number c l :: numbers (step c l) ls

/-- A level of a numbered heading. -/
def Valid (l : Nat) : Prop := 2 ≤ l ∧ l ≤ 6

@[simp] theorem length_step (c : List Nat) (l : Nat) : (step c l).length = c.length := by
  simp [step]

theorem getElem_step (c : List Nat) (l j : Nat) (h : j < (step c l).length) :
    (step c l)[j] =
      if j < l - 2 then c[j]'(by simpa using h)
      else if j = l - 2 then c[j]'(by simpa using h) + 1 else 0 := by
  simp [step]

theorem length_number {c : List Nat} {l : Nat} (hc : c.length = levels) (hl : Valid l) :
    (number c l).length = l - 1 := by
  simp only [number, List.length_take, length_step, hc, levels, Valid] at *
  omega

/-! ## What a counter counts -/

/-- Headings of level `i + 2` since the last heading shallower than that, in
levels listed latest first. -/
def since (i : Nat) : List Nat → Nat
  | [] => 0
  | l :: ls => if l < i + 2 then 0 else (if l = i + 2 then 1 else 0) + since i ls

theorem length_foldr_step (c : List Nat) (rev : List Nat) :
    (rev.foldr (fun l c => step c l) c).length = c.length := by
  induction rev <;> simp_all

theorem foldr_step_getD (rev : List Nat) (h : ∀ l ∈ rev, 2 ≤ l) (i : Nat) (hi : i < levels) :
    (rev.foldr (fun l c => step c l) zero).getD i 0 = since i rev := by
  induction rev with
  | nil => simp [zero, since, List.getD_eq_getElem?_getD, hi]
  | cons l rest ih =>
    have hl := h l (by simp)
    have ih := ih fun x hx => h x (by simp [hx])
    have hlen : (rest.foldr (fun l c => step c l) zero).length = levels := by
      simp [length_foldr_step, zero]
    simp only [List.foldr_cons, List.getD_eq_getElem?_getD, since] at *
    rw [List.getElem?_eq_getElem (by simp [hlen, hi])] at *
    simp only [Option.getD_some] at *
    rw [getElem_step]
    split <;> split <;> (try split) <;> simp_all <;> omega

/-- The counters after the headings `ls`. -/
theorem foldl_step_getD (ls : List Nat) (h : ∀ l ∈ ls, 2 ≤ l) (i : Nat) (hi : i < levels) :
    (ls.foldl step zero).getD i 0 = since i ls.reverse := by
  rw [← List.reverse_reverse ls, List.foldl_reverse, List.reverse_reverse]
  exact foldr_step_getD _ (by simpa using h) i hi

theorem length_foldl_step (c : List Nat) (ls : List Nat) :
    (ls.foldl step c).length = c.length := by
  induction ls generalizing c <;> simp_all

theorem numbers_getElem_eq (c : List Nat) (ls : List Nat) (k : Nat) (hk : k < ls.length) :
    (numbers c ls)[k]'(by
        induction ls generalizing c k with
        | nil => simp at hk
        | cons l ls ih => cases k <;> simp_all [numbers]) =
      number ((ls.take k).foldl step c) ls[k] := by
  induction ls generalizing c k with
  | nil => simp at hk
  | cons l ls ih =>
    cases k with
    | zero => simp [numbers]
    | succ k => simp [numbers, ih (step c l) k (by simpa using hk)]

/-- Part `i` of the number of the `k`-th heading counts the headings of level
`i + 2` since the last heading shallower than that, up to and including the
`k`-th. -/
theorem numbers_getElem (ls : List Nat) (h : ∀ l ∈ ls, Valid l) (k : Nat) (hk : k < ls.length)
    (hk' : k < (numbers zero ls).length) :
    (numbers zero ls)[k] =
      (List.range (ls[k] - 1)).map fun i => since i (ls.take (k + 1)).reverse := by
  rw [numbers_getElem_eq zero ls k hk]
  have hv := h ls[k] (List.getElem_mem hk)
  have h2 : ∀ l ∈ ls.take (k + 1), 2 ≤ l := fun l hl => (h l (List.mem_of_mem_take hl)).1
  have hstep : step ((ls.take k).foldl step zero) ls[k] = (ls.take (k + 1)).foldl step zero := by
    rw [List.take_add_one, List.getElem?_eq_getElem hk, Option.toList_some, List.foldl_append]
    rfl
  have hlen : ((ls.take (k + 1)).foldl step zero).length = levels := by
    simp [length_foldl_step, zero]
  have hn : number ((ls.take k).foldl step zero) ls[k] =
      ((ls.take (k + 1)).foldl step zero).take (ls[k] - 1) := by
    simp only [number, hstep]
  rw [hn]
  simp only [Valid, levels] at hv hlen
  apply List.ext_getElem
  · simp only [List.length_take, hlen, List.length_map, List.length_range]; omega
  · intro i h1 h2'
    simp only [List.getElem_take, List.getElem_map, List.getElem_range]
    have hi : i < levels := by
      simp only [List.length_take, hlen] at h1; simp only [levels]; omega
    rw [← foldl_step_getD _ h2 i hi, List.getD_eq_getElem?_getD,
      List.getElem?_eq_getElem (by simp only [hlen]; simp only [levels] at hi; omega),
      Option.getD_some]

/-! ## Numbers increase lexicographically -/

theorem lex_append_left {p a b : List Nat} :
    List.Lex (· < ·) (p ++ a) (p ++ b) ↔ List.Lex (· < ·) a b := by
  induction p with
  | nil => exact Iff.rfl
  | cons x p ih =>
    constructor
    · intro hl
      cases hl with
      | cons h => exact ih.mp h
      | rel h => exact absurd h (Nat.lt_irrefl x)
    · intro hl; exact List.Lex.cons (ih.mpr hl)

/-- A counted heading moves the counters up in lexicographic order. -/
theorem lt_step {c : List Nat} {l : Nat} (hc : c.length = levels) (hl : Valid l) :
    c < step c l := by
  rw [← List.lex_lt]
  simp only [Valid, levels] at hl hc
  have hsplit : c = c.take (l - 2) ++ c.drop (l - 2) := (List.take_append_drop _ _).symm
  have hstep : step c l = c.take (l - 2) ++ (step c l).drop (l - 2) := by
    apply List.ext_getElem
    · simp; omega
    · intro j h1 h2
      by_cases hj : j < l - 2
      · rw [List.getElem_append_left (by simp; omega)]
        simp [getElem_step, hj]
      · rw [List.getElem_append_right (by simp; omega)]
        simp only [List.getElem_drop, List.length_take]
        congr 1; omega
  rw [hstep]
  conv => lhs; rw [hsplit]
  rw [lex_append_left]
  have hd : l - 2 < c.length := by omega
  have hd' : l - 2 < (step c l).length := by simpa using hd
  rw [List.drop_eq_getElem_cons (l := c) hd, List.drop_eq_getElem_cons (l := step c l) hd']
  apply List.Lex.rel
  simp [getElem_step]

/-- Pads a number with zeros to the length of the counters. -/
def pad (n : Nat) (x : List Nat) : List Nat := x ++ List.replicate (n - x.length) 0

theorem length_pad {n : Nat} {x : List Nat} (h : x.length ≤ n) : (pad n x).length = n := by
  simp [pad]; omega

theorem not_lt_replicate_zero (n : Nat) (x : List Nat) (hx : n ≤ x.length) :
    ¬ List.Lex (· < ·) x (List.replicate n 0) := by
  induction n generalizing x with
  | zero => intro h; cases h
  | succ n ih =>
    intro h
    cases x with
    | nil => simp at hx
    | cons y x =>
      cases h with
      | cons h => exact ih x (by simpa using hx) h
      | rel h => exact Nat.not_lt_zero _ h

/-- Comparing padded numbers compares the numbers. -/
theorem lt_of_pad_lt (n : Nat) (a b : List Nat) (ha : a.length ≤ n) (hb : b.length ≤ n)
    (h : List.Lex (· < ·) (pad n a) (pad n b)) : List.Lex (· < ·) a b := by
  induction n generalizing a b with
  | zero =>
    simp only [Nat.le_zero, List.length_eq_zero_iff] at ha hb
    subst ha hb; cases h
  | succ n ih =>
    cases b with
    | nil =>
      have hb' : pad (n + 1) [] = List.replicate (n + 1) 0 := by simp [pad]
      rw [hb'] at h
      exact absurd h (not_lt_replicate_zero (n + 1) _ (Nat.le_of_eq (length_pad ha).symm))
    | cons y b =>
      cases a with
      | nil => exact List.Lex.nil
      | cons x a =>
        simp only [List.length_cons] at ha hb
        have hpa : pad (n + 1) (x :: a) = x :: pad n a := by simp [pad]
        have hpb : pad (n + 1) (y :: b) = y :: pad n b := by simp [pad]
        rw [hpa, hpb] at h
        cases h with
        | cons h => exact List.Lex.cons (ih a b (by omega) (by omega) h)
        | rel h => exact List.Lex.rel h

theorem pad_number {c : List Nat} {l : Nat} (hc : c.length = levels) (hl : Valid l) :
    pad levels (number c l) = step c l := by
  simp only [Valid, levels] at hl hc
  apply List.ext_getElem
  · simp [pad, number, hc, levels]; omega
  · intro j h1 h2
    unfold pad at h1 ⊢
    by_cases hj : j < l - 1
    · rw [List.getElem_append_left (by simp [number, hc]; omega)]
      simp [number]
    · rw [List.getElem_append_right (by simp [number, hc]; omega)]
      rw [getElem_step]
      simp [show ¬ j < l - 2 by omega, show j ≠ l - 2 by omega]

/-- Every later number pads to more than the counters it starts from. -/
theorem lt_pad_of_mem (c : List Nat) (ls : List Nat) (hc : c.length = levels)
    (h : ∀ l ∈ ls, Valid l) : ∀ y ∈ numbers c ls, c < pad levels y := by
  induction ls generalizing c with
  | nil => simp [numbers]
  | cons l ls ih =>
    intro y hy
    have hl := h l (by simp)
    have hlt := lt_step hc hl
    simp only [numbers, List.mem_cons] at hy
    rcases hy with rfl | hy
    · rw [pad_number hc hl]; exact hlt
    · exact List.lt_trans hlt (ih (step c l) (by simpa using hc) (fun x hx => h x (by simp [hx])) y hy)

theorem length_le_of_mem (c : List Nat) (ls : List Nat) (hc : c.length = levels)
    (h : ∀ l ∈ ls, Valid l) : ∀ y ∈ numbers c ls, y.length ≤ levels := by
  induction ls generalizing c with
  | nil => simp [numbers]
  | cons l ls ih =>
    intro y hy
    simp only [numbers, List.mem_cons] at hy
    rcases hy with rfl | hy
    · have hl := h l (by simp)
      rw [length_number hc hl]
      simp only [Valid, levels] at hl ⊢
      omega
    · exact ih (step c l) (by simpa using hc) (fun x hx => h x (by simp [hx])) y hy

/-- The numbers increase strictly in lexicographic order. -/
theorem numbers_pairwise_lt (c : List Nat) (ls : List Nat) (hc : c.length = levels)
    (h : ∀ l ∈ ls, Valid l) : (numbers c ls).Pairwise (· < ·) := by
  induction ls generalizing c with
  | nil => simp [numbers]
  | cons l ls ih =>
    have hl := h l (by simp)
    have hc' : (step c l).length = levels := by simpa using hc
    have hls : ∀ x ∈ ls, Valid x := fun x hx => h x (by simp [hx])
    simp only [numbers, List.pairwise_cons]
    refine ⟨fun y hy => ?_, ih _ hc' hls⟩
    have hlt := lt_pad_of_mem _ ls hc' hls y hy
    rw [← pad_number hc hl] at hlt
    rw [← List.lex_lt] at hlt ⊢
    have hlen := length_number hc hl
    simp only [Valid] at hl
    exact lt_of_pad_lt levels _ _ (by simp only [levels]; omega)
      (length_le_of_mem _ ls hc' hls y hy) hlt

/-- No number is given twice. -/
theorem numbers_nodup (ls : List Nat) (h : ∀ l ∈ ls, Valid l) : (numbers zero ls).Nodup := by
  unfold List.Nodup
  refine (numbers_pairwise_lt zero ls (by simp [zero]) h).imp ?_
  intro a b hlt heq
  subst heq
  exact List.lt_irrefl _ hlt

end Puzzle.Counters
