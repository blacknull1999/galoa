import Mathlib
/-- The square of the mean of x and y+c is at most the mean of the squares. -/
theorem fe_qm_sq (x y c : ℝ) : ((x + c + y) / 2) ^ 2 ≤ (x ^ 2 + (y + c) ^ 2) / 2 := by
  nlinarith [sq_nonneg (x - y), sq_nonneg (x - c), sq_nonneg (y - c), sq_nonneg (x - y - c), sq_nonneg (y - x - c), sq_nonneg (c - x - y)]

/-- The product of x and y+c is at most the square of their mean. -/
theorem fe_gm_sq (x y c : ℝ) : x * (y + c) ≤ ((x + c + y) / 2) ^ 2 := by
  nlinarith [sq_nonneg (x - y), sq_nonneg (x - c), sq_nonneg (y - c), sq_nonneg (x - y - c), sq_nonneg (y - x - c), sq_nonneg (c - x - y)]

/-- A number whose square is at most s is at most the square root of s. -/
theorem fe_le_sqrt_step {s t : ℝ} (h : t ^ 2 ≤ s) : Real.sqrt s ≥ t := by
  exact Real.le_sqrt_of_sq_le h

/-- If s is at most the square of a nonnegative t, then the square root of s is at most t. -/
theorem fe_sqrt_le_step {s t : ℝ} (ht : 0 ≤ t) (h : s ≤ t ^ 2) : t ≥ Real.sqrt s := by
  exact (Real.sqrt_le_left ht).mpr h

/-- Squaring the inequality t ≤ √s for positive t. -/
theorem fe_sq_le_of_le_sqrt {s t : ℝ} (ht : 0 < t) (h : t ≤ Real.sqrt s) : t ^ 2 ≤ s := by
  exact (Real.le_sqrt' ht).mp h

/-- Squaring the inequality √s ≤ t. -/
theorem fe_le_sq_of_sqrt_le {s t : ℝ} (h : Real.sqrt s ≤ t) : s ≤ t ^ 2 := by
  have h0 : 0 ≤ Real.sqrt s := Real.sqrt_nonneg s
  rcases le_total 0 s with hs | hs
  · have h1 : Real.sqrt s * Real.sqrt s = s := Real.mul_self_sqrt hs
    nlinarith [mul_self_nonneg (t - Real.sqrt s), mul_nonneg h0 (sub_nonneg.mpr h)]
  · exact le_trans hs (sq_nonneg t)

/-- The left inequality of the problem in squared form. -/
theorem fe_left_sq {x y a b : ℝ} (ha : 0 < a) (hy : 0 < y)
    (h : Real.sqrt ((x ^ 2 + b ^ 2) / 2) ≥ (a + y) / 2) :
    (a + y) ^ 2 ≤ 2 * (x ^ 2 + b ^ 2) := by
  have ht : 0 < (a + y) / 2 := by linarith
  have h2 : ((a + y) / 2) ^ 2 ≤ (x ^ 2 + b ^ 2) / 2 := fe_sq_le_of_le_sqrt ht h
  nlinarith [h2]

/-- The right inequality of the problem in squared form. -/
theorem fe_right_sq {x y a b : ℝ} (h : (a + y) / 2 ≥ Real.sqrt (x * b)) :
    4 * (x * b) ≤ (a + y) ^ 2 := by
  have h2 : x * b ≤ ((a + y) / 2) ^ 2 := fe_le_sq_of_sqrt_le h
  nlinarith [h2]

/-- Substituting x = f(y) forces f(f(y)) = 2 f(y) - y. -/
theorem fe_double {A y b : ℝ} (hA : 0 < A) (hy : 0 < y) (hb : 0 < b)
    (h1 : (A + y) ^ 2 ≤ 2 * (b ^ 2 + b ^ 2)) (h2 : 4 * (b * b) ≤ (A + y) ^ 2) :
    A = 2 * b - y := by
  nlinarith

/-- The next point of an orbit is positive. -/
theorem fe_orbit_pos {f : ℝ → ℝ} {z d : ℝ} (hpos : ∀ x : ℝ, 0 < x → 0 < f x)
    (hz : 0 < z) (hfz : f z = z + d) : 0 < z + d := by
  exact lt_of_lt_of_eq (hpos z hz) hfz

/-- The difference f(z) - z is the same at the next point of the orbit. -/
theorem fe_orbit_next {f : ℝ → ℝ} {z d : ℝ}
    (hff : ∀ x : ℝ, 0 < x → f (f x) = 2 * f x - x)
    (hz : 0 < z) (hfz : f z = z + d) : f (z + d) = z + d + d := by
  have h := hff z hz
  rw [hfz] at h
  linarith

/-- By induction, the orbit of z is the arithmetic progression z + n d. -/
theorem fe_orbit {f : ℝ → ℝ} (hpos : ∀ x : ℝ, 0 < x → 0 < f x)
    (hff : ∀ x : ℝ, 0 < x → f (f x) = 2 * f x - x) :
    ∀ z d : ℝ, 0 < z → f z = z + d →
      ∀ n : ℕ, 0 < z + (n : ℝ) * d ∧ f (z + (n : ℝ) * d) = z + (n : ℝ) * d + d := by
  intro z d hz hfz n
  induction n with
  | zero =>
    have e : z + ((0 : ℕ) : ℝ) * d = z := by simp
    rw [e]
    exact ⟨hz, hfz⟩
  | succ k ih =>
    obtain ⟨h0, h1⟩ := ih
    have e : z + ((k + 1 : ℕ) : ℝ) * d = z + (k : ℝ) * d + d := by
      push_cast
      ring
    rw [e]
    exact ⟨fe_orbit_pos hpos h0 h1, fe_orbit_next hff h0 h1⟩

/-- A progression with negative difference is nonpositive once the index is large. -/
theorem fe_neg_arith {y d N : ℝ} (hd : d < 0) (h : y / (-d) < N) : y + N * d ≤ 0 := by
  first | (rw [div_lt_iff₀ (by linarith)] at *; nlinarith) | (rw [lt_div_iff₀ (by linarith)] at *; nlinarith)

/-- A progression that stays positive has nonnegative difference. -/
theorem fe_nonneg_of_orbit {y d : ℝ} (h : ∀ n : ℕ, 0 < y + (n : ℝ) * d) : 0 ≤ d := by
  by_contra hd
  have hd' : d < 0 := not_le.mp hd
  obtain ⟨N, hN⟩ := exists_nat_gt (y / (-d))
  exact absurd (h N) (not_lt.mpr (fe_neg_arith hd' hN))

/-- The left inequality bounds the change of the difference f(x) - x. -/
theorem fe_diff_bound {x y a b : ℝ} (hx : 0 < x) (hy : 0 < y) (hb : 0 ≤ b) (hab : b ≤ a)
    (h : (x + a + y) ^ 2 ≤ 2 * (x ^ 2 + (y + b) ^ 2)) :
    (a - b) * x ≤ (x - (y + b)) ^ 2 := by
  nlinarith

/-- Clearing the denominator when choosing a large index. -/
theorem fe_large_arith {a K x M : ℝ} (ha : 0 < a) (h : (K - x) / a < M) :
    K < x + M * a := by
  first | (rw [div_lt_iff₀ (by linarith)] at *; nlinarith) | (rw [lt_div_iff₀ (by linarith)] at *; nlinarith)

/-- A progression with positive difference exceeds any bound. -/
theorem fe_exists_large {a : ℝ} (ha : 0 < a) (K x : ℝ) : ∃ m : ℕ, K < x + (m : ℝ) * a := by
  obtain ⟨m, hm⟩ := exists_nat_gt ((K - x) / a)
  exact ⟨m, fe_large_arith ha hm⟩

/-- The floor of t/b times b is at most t. -/
theorem fe_floor_mul_le {t b : ℝ} (hb : 0 < b) (ht : 0 ≤ t) :
    ((⌊t / b⌋₊ : ℕ) : ℝ) * b ≤ t := by
  have h1 : ((⌊t / b⌋₊ : ℕ) : ℝ) ≤ t / b := Nat.floor_le (div_nonneg ht hb.le)
  have h2 : t / b * b = t := by
    field_simp
  have h3 := mul_le_mul_of_nonneg_right h1 hb.le
  rw [h2] at h3
  exact h3

/-- t is less than the floor of t/b times b, plus b. -/
theorem fe_lt_floor_mul {t b : ℝ} (hb : 0 < b) :
    t < ((⌊t / b⌋₊ : ℕ) : ℝ) * b + b := by
  have h1 : t / b < ((⌊t / b⌋₊ : ℕ) : ℝ) + 1 := Nat.lt_floor_add_one (t / b)
  have h2 : t / b * b = t := by
    field_simp
  have h3 := mul_lt_mul_of_pos_right h1 hb
  rw [h2] at h3
  linarith

/-- Every nonnegative t lies within b above some natural multiple of b. -/
theorem fe_exists_near {t b : ℝ} (hb : 0 < b) (ht : 0 ≤ t) :
    ∃ n : ℕ, (n : ℝ) * b ≤ t ∧ t ≤ (n : ℝ) * b + b :=
  ⟨⌊t / b⌋₊, fe_floor_mul_le hb ht, (fe_lt_floor_mul hb).le⟩

/-- Squaring preserves the inequality u ≤ b for nonnegative u. -/
theorem fe_sq_le_of_between {u b : ℝ} (h0 : 0 ≤ u) (h1 : u ≤ b) : u ^ 2 ≤ b ^ 2 := by
  nlinarith

/-- Multiplying out a strict inequality with a positive denominator. -/
theorem fe_lt_mul_of_div_lt {B c X : ℝ} (hc : 0 < c) (h : B / c < X) : B < c * X := by
  first | (rw [div_lt_iff₀ (by linarith)] at *; nlinarith) | (rw [lt_div_iff₀ (by linarith)] at *; nlinarith)

/-- Comparing far points of two orbits: one positive difference is at most the other. -/
theorem fe_d_le {f : ℝ → ℝ}
    (hL : ∀ x y : ℝ, 0 < x → 0 < y → (f x + y) ^ 2 ≤ 2 * (x ^ 2 + (f y) ^ 2))
    (horb : ∀ z d : ℝ, 0 < z → f z = z + d →
      ∀ n : ℕ, 0 < z + (n : ℝ) * d ∧ f (z + (n : ℝ) * d) = z + (n : ℝ) * d + d)
    {x y a b : ℝ} (hx : 0 < x) (hy : 0 < y) (ha : 0 < a) (hb : 0 < b)
    (hfx : f x = x + a) (hfy : f y = y + b) : a ≤ b := by
  by_contra hcon
  have hab : b < a := not_le.mp hcon
  have hc : 0 < a - b := sub_pos.mpr hab
  have hb2 : 0 ≤ b ^ 2 / (a - b) := div_nonneg (sq_nonneg b) hc.le
  obtain ⟨m, hm⟩ := fe_exists_large ha (y + b + b ^ 2 / (a - b)) x
  have ht : 0 ≤ x + (m : ℝ) * a - (y + b) := by linarith
  obtain ⟨n, hn1, hn2⟩ := fe_exists_near hb ht
  obtain ⟨hX, hfX⟩ := horb x a hx hfx m
  obtain ⟨hY, hfY⟩ := horb y b hy hfy n
  have h := hL _ _ hX hY
  rw [hfX, hfY] at h
  have h3 := fe_diff_bound hX hY hb.le hab.le h
  have h4 : (x + (m : ℝ) * a - (y + (n : ℝ) * b + b)) ^ 2 ≤ b ^ 2 :=
    fe_sq_le_of_between (by linarith) (by linarith)
  have h5 : b ^ 2 / (a - b) < x + (m : ℝ) * a := by linarith
  have h6 : b ^ 2 < (a - b) * (x + (m : ℝ) * a) := fe_lt_mul_of_div_lt hc h5
  exact absurd (lt_of_lt_of_le h6 (le_trans h3 h4)) (lt_irrefl _)

/-- A point within b above a fixed point p cannot have difference b. -/
theorem fe_fixed_step {p x b : ℝ} (hp : 0 < p) (hb : 0 < b) (h1 : p ≤ x) (h2 : x ≤ p + b)
    (h : (x + b + p) ^ 2 ≤ 2 * (x ^ 2 + p ^ 2)) : False := by
  nlinarith

/-- Points within b above a fixed point are fixed. -/
theorem fe_fixed_near {f : ℝ → ℝ} {b p x : ℝ}
    (hL : ∀ x y : ℝ, 0 < x → 0 < y → (f x + y) ^ 2 ≤ 2 * (x ^ 2 + (f y) ^ 2))
    (hdich : ∀ x : ℝ, 0 < x → f x = x ∨ f x = x + b)
    (hb : 0 < b) (hp : 0 < p) (hfp : f p = p) (h1 : p ≤ x) (h2 : x ≤ p + b) :
    f x = x := by
  have hx : 0 < x := lt_of_lt_of_le hp h1
  rcases hdich x hx with h | h
  · exact h
  · exfalso
    have h3 := hL x p hx hp
    rw [h, hfp] at h3
    exact fe_fixed_step hp hb h1 h2 h3

/-- By induction, all points of [p, p + n b] are fixed when p is fixed. -/
theorem fe_fixed_interval {f : ℝ → ℝ} {b p : ℝ}
    (hL : ∀ x y : ℝ, 0 < x → 0 < y → (f x + y) ^ 2 ≤ 2 * (x ^ 2 + (f y) ^ 2))
    (hdich : ∀ x : ℝ, 0 < x → f x = x ∨ f x = x + b)
    (hb : 0 < b) (hp : 0 < p) (hfp : f p = p) :
    ∀ n : ℕ, ∀ x : ℝ, p ≤ x → x ≤ p + (n : ℝ) * b → f x = x := by
  intro n
  induction n with
  | zero =>
    intro x h1 h2
    have h3 : x ≤ p := by simpa using h2
    have hxp : x = p := le_antisymm h3 h1
    rw [hxp]
    exact hfp
  | succ k ih =>
    intro x h1 h2
    have h3 : x ≤ p + (k : ℝ) * b + b := by
      push_cast at h2
      linarith
    rcases le_total x (p + b) with h | h
    · exact fe_fixed_near hL hdich hb hp hfp h1 h
    · have hq : f (x - b) = x - b := ih (x - b) (by linarith) (by linarith)
      have hq0 : 0 < x - b := by linarith
      exact fe_fixed_near hL hdich hb hq0 hq (by linarith) (by linarith)

/-- A fixed point cannot coexist with a point of positive difference b. -/
theorem fe_no_fixed {f : ℝ → ℝ} {b y p : ℝ}
    (hL : ∀ x y : ℝ, 0 < x → 0 < y → (f x + y) ^ 2 ≤ 2 * (x ^ 2 + (f y) ^ 2))
    (horb : ∀ z d : ℝ, 0 < z → f z = z + d →
      ∀ n : ℕ, 0 < z + (n : ℝ) * d ∧ f (z + (n : ℝ) * d) = z + (n : ℝ) * d + d)
    (hdich : ∀ x : ℝ, 0 < x → f x = x ∨ f x = x + b)
    (hb : 0 < b) (hy : 0 < y) (hfy : f y = y + b) (hp : 0 < p) (hfp : f p = p) :
    False := by
  obtain ⟨m, hm⟩ := fe_exists_large hb p y
  obtain ⟨_, hfY⟩ := horb y b hy hfy m
  obtain ⟨n, hn⟩ := fe_exists_large hb (y + (m : ℝ) * b) p
  have h := fe_fixed_interval hL hdich hb hp hfp n (y + (m : ℝ) * b) hm.le hn.le
  linarith

/-- The squared inequalities force f(x) = x + c on the positive reals. -/
theorem fe_forward {f : ℝ → ℝ} (hpos : ∀ x : ℝ, 0 < x → 0 < f x)
    (hL : ∀ x y : ℝ, 0 < x → 0 < y → (f x + y) ^ 2 ≤ 2 * (x ^ 2 + (f y) ^ 2))
    (hR : ∀ x y : ℝ, 0 < x → 0 < y → 4 * (x * f y) ≤ (f x + y) ^ 2) :
    ∃ c : ℝ, 0 ≤ c ∧ ∀ x : ℝ, 0 < x → f x = x + c := by
  have hff : ∀ x : ℝ, 0 < x → f (f x) = 2 * f x - x := fun x hx =>
    fe_double (hpos _ (hpos x hx)) hx (hpos x hx)
      (hL (f x) x (hpos x hx) hx) (hR (f x) x (hpos x hx) hx)
  have horb := fe_orbit hpos hff
  have hd : ∀ x : ℝ, 0 < x → 0 ≤ f x - x := by
    intro x hx
    have hfx : f x = x + (f x - x) := by ring
    exact fe_nonneg_of_orbit (fun n => (horb x (f x - x) hx hfx n).1)
  by_cases hall : ∀ x : ℝ, 0 < x → f x = x
  · exact ⟨0, le_refl 0, fun x hx => by linarith [hall x hx]⟩
  · obtain ⟨y, hy'⟩ := not_forall.mp hall
    obtain ⟨hy, hne⟩ := Classical.not_imp.mp hy'
    have hb : 0 < f y - y :=
      lt_of_le_of_ne (hd y hy) (fun h => hne (by linarith))
    have hfy : f y = y + (f y - y) := by ring
    have hdich : ∀ x : ℝ, 0 < x → f x = x ∨ f x = x + (f y - y) := by
      intro x hx
      have hfx : f x = x + (f x - x) := by ring
      rcases (hd x hx).eq_or_lt with h | h
      · left
        linarith
      · right
        have h1 := fe_d_le hL horb hx hy h hb hfx hfy
        have h2 := fe_d_le hL horb hy hx hb h hfy hfx
        linarith
    refine ⟨f y - y, hb.le, fun x hx => ?_⟩
    rcases hdich x hx with h | h
    · exact (fe_no_fixed hL horb hdich hb hy hfy hx h).elim
    · exact h

/-- The solutions are exactly the functions f(x) = x + c with c ≥ 0. -/
theorem goal (f : {x : ℝ // 0 < x} → {x : ℝ // 0 < x}) :
    (∀ x y : {x : ℝ // 0 < x},
      Real.sqrt (((x : ℝ) ^ 2 + (f y : ℝ) ^ 2) / 2) ≥ ((f x : ℝ) + (y : ℝ)) / 2 ∧
      ((f x : ℝ) + (y : ℝ)) / 2 ≥ Real.sqrt ((x : ℝ) * (f y : ℝ))) ↔
    ∃ c : ℝ, 0 ≤ c ∧ ∀ x : {x : ℝ // 0 < x}, (f x : ℝ) = (x : ℝ) + c := by
  constructor
  · intro h
    have hex : ∃ g : ℝ → ℝ, ∀ (x : ℝ) (hx : 0 < x),
        g x = ((f ⟨x, hx⟩ : {x : ℝ // 0 < x}) : ℝ) :=
      ⟨fun x => if hx : 0 < x then ((f ⟨x, hx⟩ : {x : ℝ // 0 < x}) : ℝ) else 1,
        fun x hx => by first | exact dif_pos hx | simp [hx]⟩
    obtain ⟨g, hg⟩ := hex
    have hpos : ∀ x : ℝ, 0 < x → 0 < g x := by
      intro x hx
      rw [hg x hx]
      exact (f ⟨x, hx⟩).2
    have hL : ∀ x y : ℝ, 0 < x → 0 < y → (g x + y) ^ 2 ≤ 2 * (x ^ 2 + (g y) ^ 2) := by
      intro x y hx hy
      have h1 := (h ⟨x, hx⟩ ⟨y, hy⟩).1
      rw [hg x hx, hg y hy]
      exact fe_left_sq (f ⟨x, hx⟩).2 hy h1
    have hR : ∀ x y : ℝ, 0 < x → 0 < y → 4 * (x * g y) ≤ (g x + y) ^ 2 := by
      intro x y hx hy
      have h1 := (h ⟨x, hx⟩ ⟨y, hy⟩).2
      rw [hg x hx, hg y hy]
      exact fe_right_sq h1
    obtain ⟨c, hc, hcf⟩ := fe_forward hpos hL hR
    refine ⟨c, hc, fun x => ?_⟩
    have h1 := hcf x.1 x.2
    rw [hg x.1 x.2] at h1
    exact h1
  · rintro ⟨c, hc, hf⟩ x y
    have hx : 0 < (x : ℝ) := x.2
    have hy : 0 < (y : ℝ) := y.2
    have hm : 0 ≤ ((x : ℝ) + c + (y : ℝ)) / 2 := by linarith
    rw [hf x, hf y]
    exact ⟨fe_le_sqrt_step (fe_qm_sq (x : ℝ) (y : ℝ) c),
      fe_sqrt_le_step hm (fe_gm_sq (x : ℝ) (y : ℝ) c)⟩

#print axioms goal
