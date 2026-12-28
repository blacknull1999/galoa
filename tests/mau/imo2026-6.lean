import Mathlib
theorem p6_seq_lt (a : ℕ → ℕ) (hlt : ∀ n, 1 ≤ n → a n < a (n + 1)) :
    ∀ i j, 1 ≤ i → i < j → a i < a j := by
  intros; induction ‹ℕ› <;> grind

theorem p6_seq_lt_reflect (a : ℕ → ℕ)
    (hmono : ∀ i j, 1 ≤ i → i < j → a i < a j) :
    ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j := by
  intro i j hi hj h
  by_contra hc
  rcases Nat.lt_or_ge j i with h2 | h2
  · have h3 := hmono j i hj h2
    omega
  · have h3 : i = j := by omega
    rw [h3] at h
    exact Nat.lt_irrefl _ h

theorem p6_seq_first_le (a : ℕ → ℕ)
    (hmono : ∀ i j, 1 ≤ i → i < j → a i < a j) :
    ∀ n, 1 ≤ n → a 1 ≤ a n := by
  intro n hn
  rcases Nat.lt_or_ge 1 n with h | h
  · exact le_of_lt (hmono 1 n le_rfl h)
  · have h2 : n = 1 := by omega
    rw [h2]

theorem p6_gcd_of_lt (a : ℕ → ℕ)
    (hgcd : ∀ n, 1 ≤ n → ∀ i, 1 ≤ i → i ≤ n → 1 < Nat.gcd (a (n + 1)) (a i)) :
    ∀ i j, 1 ≤ i → i < j → 1 < Nat.gcd (a j) (a i) := by
  intros; induction ‹ℕ› <;> grind

theorem p6_gcd_pair (a : ℕ → ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (hg : ∀ i j, 1 ≤ i → i < j → 1 < Nat.gcd (a j) (a i)) :
    ∀ i j, 1 ≤ i → 1 ≤ j → 1 < Nat.gcd (a i) (a j) := by
  intros; first | omega | nlinarith | grind [Nat.gcd_comm, Nat.gcd_dvd_left, Nat.gcd_dvd_right, Nat.dvd_gcd]

theorem p6_sandwich_step (a : ℕ → ℕ) (hlt : ∀ n, 1 ≤ n → a n < a (n + 1)) (x : ℕ)
    (h : ∃ n, 1 ≤ n ∧ a n ≤ x ∧ x < a (n + 1)) :
    ∃ n, 1 ≤ n ∧ a n ≤ x + 1 ∧ x + 1 < a (n + 1) := by
  intros; first | omega | nlinarith | grind [Nat.gcd_comm, Nat.gcd_dvd_left, Nat.gcd_dvd_right, Nat.dvd_gcd]

theorem p6_sandwich (a : ℕ → ℕ) (hlt : ∀ n, 1 ≤ n → a n < a (n + 1)) (x : ℕ)
    (hx : a 1 ≤ x) :
    ∃ n, 1 ≤ n ∧ a n ≤ x ∧ x < a (n + 1) := by
  intros; induction ‹ℕ› <;> grind

theorem p6_mem_of_sandwich (a : ℕ → ℕ)
    (hmono : ∀ i j, 1 ≤ i → i < j → a i < a j)
    (hmin : ∀ n, 1 ≤ n → ∀ m, a n < m →
      (∀ i, 1 ≤ i → i ≤ n → 1 < Nat.gcd m (a i)) → a (n + 1) ≤ m)
    (x n : ℕ) (hn : 1 ≤ n) (hle : a n ≤ x) (hxlt : x < a (n + 1))
    (H : ∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) :
    a n = x := by
  by_contra hne
  have hlt : a n < x := by omega
  have h2 : a (n + 1) ≤ x := by
    apply hmin n hn x hlt
    intro i hi hin
    apply H i hi
    rcases Nat.lt_or_ge i n with h | h
    · have h3 := hmono i n hi h
      omega
    · have h3 : i = n := by omega
      rw [h3]
      exact hlt
  omega

theorem p6_mem_of_gcd (a : ℕ → ℕ) (hlt : ∀ n, 1 ≤ n → a n < a (n + 1))
    (hmono : ∀ i j, 1 ≤ i → i < j → a i < a j)
    (hmin : ∀ n, 1 ≤ n → ∀ m, a n < m →
      (∀ i, 1 ≤ i → i ≤ n → 1 < Nat.gcd m (a i)) → a (n + 1) ≤ m) :
    ∀ x, a 1 ≤ x → (∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) →
      ∃ n, 1 ≤ n ∧ a n = x := by
  intro x hx H
  obtain ⟨n, hn, hle, hxlt⟩ := p6_sandwich a hlt x hx
  exact ⟨n, hn, p6_mem_of_sandwich a hmono hmin x n hn hle hxlt H⟩

theorem p6_small_primes (x z A : ℕ) (hxz : 1 < Nat.gcd x z)
    (hs : ∀ p, Nat.Prime p → p ∣ x → p ≤ A) :
    1 < Nat.gcd (Nat.gcd x (Nat.factorial A)) z := by
  obtain ⟨p, hp, hpd⟩ := Nat.exists_prime_and_dvd (show Nat.gcd x z ≠ 1 by omega)
  have hpx : p ∣ x := Dvd.dvd.trans hpd (Nat.gcd_dvd_left x z)
  have hpz : p ∣ z := Dvd.dvd.trans hpd (Nat.gcd_dvd_right x z)
  have hpA : p ∣ Nat.factorial A := (Nat.Prime.dvd_factorial hp).2 (hs p hp hpx)
  have hd : p ∣ Nat.gcd (Nat.gcd x (Nat.factorial A)) z :=
    Nat.dvd_gcd (Nat.dvd_gcd hpx hpA) hpz
  have hpos : 0 < Nat.gcd (Nat.gcd x (Nat.factorial A)) z :=
    Nat.gcd_pos_of_pos_left _ (Nat.gcd_pos_of_pos_right _ (Nat.factorial_pos A))
  exact lt_of_lt_of_le hp.one_lt (Nat.le_of_dvd hpos hd)

theorem p6_large_prime_coprime (x A p : ℕ) (hp : Nat.Prime p) (hA : A < p) :
    Nat.Coprime p (Nat.gcd x (Nat.factorial A)) := by
  refine (Nat.Prime.coprime_iff_not_dvd hp).2 (fun h => ?_)
  have h2 : p ∣ Nat.factorial A := dvd_trans h (Nat.gcd_dvd_right _ _)
  have h3 : p ≤ A := (Nat.Prime.dvd_factorial hp).1 h2
  omega

theorem p6_large_prime_mul_le (x A p : ℕ) (hx : 0 < x) (hp : Nat.Prime p)
    (hpx : p ∣ x) (hA : A < p) :
    p * Nat.gcd x (Nat.factorial A) ≤ x := by
  have hc := p6_large_prime_coprime x A p hp hA
  exact Nat.le_of_dvd hx
    (Nat.Coprime.mul_dvd_of_dvd_of_dvd hc hpx (Nat.gcd_dvd_left x (Nat.factorial A)))

theorem p6_gcd_factorial (x A : ℕ) (hA : 0 < A) (h : 1 < Nat.gcd x A) :
    1 < Nat.gcd x (Nat.factorial A) := by
  have hpos : 0 < Nat.gcd x (Nat.factorial A) :=
    Nat.pos_of_dvd_of_pos (Nat.gcd_dvd_right _ _) (Nat.factorial_pos A)
  have hd : A ∣ Nat.factorial A := Nat.dvd_factorial hA le_rfl
  have h2 : Nat.gcd x A ∣ Nat.gcd x (Nat.factorial A) :=
    Nat.dvd_gcd (Nat.gcd_dvd_left _ _) (dvd_trans (Nat.gcd_dvd_right _ _) hd)
  exact lt_of_lt_of_le h (Nat.le_of_dvd hpos h2)

theorem p6_pow_step (m A : ℕ) (hm : 1 < m) (hA : 1 ≤ A)
    (h : ∃ e, 1 ≤ e ∧ A ≤ m ^ e ∧ m ^ e ≤ A * m) :
    ∃ e, 1 ≤ e ∧ A + 1 ≤ m ^ e ∧ m ^ e ≤ (A + 1) * m := by
  obtain ⟨e, he, h1, h2⟩ := h
  by_cases h : A + 1 ≤ m ^ e
  · exact ⟨e, he, h, le_trans h2 (Nat.mul_le_mul_right m (Nat.le_succ A))⟩
  · have h3 : m ^ e = A :=
      Nat.le_antisymm (Nat.le_of_lt_succ (Nat.lt_of_not_le h)) h1
    have h4 : A * 2 ≤ A * m := Nat.mul_le_mul_left A hm
    refine ⟨e + 1, by omega, ?_, ?_⟩
    · rw [pow_succ, h3]
      omega
    · rw [pow_succ, h3]
      exact Nat.mul_le_mul_right m (Nat.le_succ A)

theorem p6_pow_window (m A : ℕ) (hm : 1 < m) (hA : 1 ≤ A) :
    ∃ e, 1 ≤ e ∧ A ≤ m ^ e ∧ m ^ e ≤ A * m := by
  induction A with
  | zero => omega
  | succ A ih =>
    by_cases h : 1 ≤ A
    · exact p6_pow_step m A hm h (ih h)
    · have h0 : A = 0 := by omega
      subst h0
      refine ⟨1, le_rfl, ?_, ?_⟩
      · rw [pow_one]; omega
      · rw [pow_one]; first | omega | simp

theorem p6_pow_lt (m A p x y : ℕ) (hm : 0 < m) (hA : A < p) (hpx : p * m ≤ x)
    (hy : y ≤ A * m) : y < x := by
  intros; first | omega | nlinarith | grind [Nat.gcd_comm, Nat.gcd_dvd_left, Nat.gcd_dvd_right, Nat.dvd_gcd]

theorem p6_window (x A p : ℕ) (hA : 1 < A) (hx : 0 < x) (hxA : 1 < Nat.gcd x A)
    (hp : Nat.Prime p) (hpx : p ∣ x) (hAp : A < p) :
    ∃ e, 1 ≤ e ∧ A ≤ (Nat.gcd x (Nat.factorial A)) ^ e ∧
      (Nat.gcd x (Nat.factorial A)) ^ e < x := by
  have hg : 1 < Nat.gcd x (Nat.factorial A) :=
    p6_gcd_factorial x A (by omega) hxA
  obtain ⟨e, he, h1, h2⟩ :=
    p6_pow_window (Nat.gcd x (Nat.factorial A)) A hg (by omega)
  exact ⟨e, he, h1,
    p6_pow_lt (Nat.gcd x (Nat.factorial A)) A p x _
      (Nat.lt_trans Nat.zero_lt_one hg) hAp
      (p6_large_prime_mul_le x A p hx hp hpx hAp) h2⟩

theorem p6_gcd_swap (x y L : ℕ) (h : 1 < Nat.gcd (Nat.gcd y L) x) :
    1 < Nat.gcd (Nat.gcd x L) y := by
  grind

theorem p6_gcd_pow (m z e : ℕ) (hm : 0 < m) (he : 1 ≤ e) (h : 1 < Nat.gcd m z) :
    1 < Nat.gcd (m ^ e) z := by
  have hpos : 0 < Nat.gcd (m ^ e) z :=
    Nat.pos_of_dvd_of_pos (Nat.gcd_dvd_left _ _) (pow_pos hm e)
  have hd : m ∣ m ^ e := dvd_pow_self m (by omega)
  have h2 : Nat.gcd m z ∣ Nat.gcd (m ^ e) z :=
    Nat.dvd_gcd (dvd_trans (Nat.gcd_dvd_left _ _) hd) (Nat.gcd_dvd_right _ _)
  exact lt_of_lt_of_le h (Nat.le_of_dvd hpos h2)

theorem p6_gcd_of_pow (m z e : ℕ) (hm : 0 < m) (h : 1 < Nat.gcd (m ^ e) z) :
    1 < Nat.gcd m z := by
  obtain ⟨p, hp, hpd⟩ := Nat.exists_prime_and_dvd (show Nat.gcd (m ^ e) z ≠ 1 from ne_of_gt h)
  have hpm : p ∣ m :=
    hp.dvd_of_dvd_pow (Dvd.dvd.trans hpd (Nat.gcd_dvd_left (m ^ e) z))
  have hpz : p ∣ z := Dvd.dvd.trans hpd (Nat.gcd_dvd_right (m ^ e) z)
  have hpos : 0 < Nat.gcd m z := Nat.gcd_pos_of_pos_left _ hm
  exact lt_of_lt_of_le hp.one_lt (Nat.le_of_dvd hpos (Nat.dvd_gcd hpm hpz))

theorem p6_pow_mem (a : ℕ → ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (hrefl : ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j)
    (hmem : ∀ x, a 1 ≤ x → (∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) →
      ∃ n, 1 ≤ n ∧ a n = x)
    (i : ℕ) (hi : 1 ≤ i)
    (IH : ∀ k, 1 ≤ k → k < i → ∀ j, 1 ≤ j →
      1 < Nat.gcd (Nat.gcd (a k) (Nat.factorial (a 1))) (a j))
    (e : ℕ) (he : 1 ≤ e)
    (hlo : a 1 ≤ (Nat.gcd (a i) (Nat.factorial (a 1))) ^ e)
    (hhi : (Nat.gcd (a i) (Nat.factorial (a 1))) ^ e < a i) :
    ∃ n, 1 ≤ n ∧ a n = (Nat.gcd (a i) (Nat.factorial (a 1))) ^ e := by
  apply hmem _ hlo
  intro k hk hlt
  have hki : k < i := hrefl k i hk hi (lt_trans hlt hhi)
  have h2 := p6_gcd_swap (a i) (a k) (Nat.factorial (a 1)) (IH k hk hki i hi)
  have hpos : 0 < Nat.gcd (a i) (Nat.factorial (a 1)) :=
    Nat.pos_of_dvd_of_pos (Nat.gcd_dvd_right _ _) (Nat.factorial_pos _)
  exact p6_gcd_pow _ (a k) e hpos he h2

theorem p6_large_prime_case (a : ℕ → ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (hpair : ∀ i j, 1 ≤ i → 1 ≤ j → 1 < Nat.gcd (a i) (a j))
    (hrefl : ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j)
    (hmem : ∀ x, a 1 ≤ x → (∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) →
      ∃ n, 1 ≤ n ∧ a n = x)
    (i : ℕ) (hi : 1 ≤ i)
    (IH : ∀ k, 1 ≤ k → k < i → ∀ j, 1 ≤ j →
      1 < Nat.gcd (Nat.gcd (a k) (Nat.factorial (a 1))) (a j))
    (p : ℕ) (hp : Nat.Prime p) (hpi : p ∣ a i) (hlarge : a 1 < p) :
    ∀ j, 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a i) (Nat.factorial (a 1))) (a j) := by
  intro j hj
  have h0 : 0 < a i := lt_trans Nat.zero_lt_one (h1 i hi)
  have hxA : 1 < Nat.gcd (a i) (a 1) := hpair i 1 hi le_rfl
  obtain ⟨e, he, hlo, hhi⟩ :=
    p6_window (a i) (a 1) p (h1 1 le_rfl) h0 hxA hp hpi hlarge
  obtain ⟨n, hn, hna⟩ := p6_pow_mem a h1 hrefl hmem i hi IH e he hlo hhi
  have h := hpair n j hn hj
  rw [hna] at h
  exact p6_gcd_of_pow _ _ e (Nat.gcd_pos_of_pos_left _ h0) h

theorem p6_key_step (a : ℕ → ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (hpair : ∀ i j, 1 ≤ i → 1 ≤ j → 1 < Nat.gcd (a i) (a j))
    (hrefl : ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j)
    (hmem : ∀ x, a 1 ≤ x → (∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) →
      ∃ n, 1 ≤ n ∧ a n = x)
    (i : ℕ) (hi : 1 ≤ i)
    (IH : ∀ k, 1 ≤ k → k < i → ∀ j, 1 ≤ j →
      1 < Nat.gcd (Nat.gcd (a k) (Nat.factorial (a 1))) (a j)) :
    ∀ j, 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a i) (Nat.factorial (a 1))) (a j) := by
  by_cases h : ∃ p, Nat.Prime p ∧ p ∣ a i ∧ a 1 < p
  · obtain ⟨p, hp, hpi, hl⟩ := h
    exact p6_large_prime_case a h1 hpair hrefl hmem i hi IH p hp hpi hl
  · intro j hj
    refine p6_small_primes (a i) (a j) (a 1) (hpair i j hi hj) ?_
    intro p hp hd
    by_contra hc
    exact h ⟨p, hp, hd, by omega⟩

theorem p6_key_all (a : ℕ → ℕ) (L : ℕ)
    (hstep : ∀ i, 1 ≤ i →
      (∀ k, 1 ≤ k → k < i → ∀ j, 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a k) L) (a j)) →
      ∀ j, 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a i) L) (a j)) :
    ∀ i j, 1 ≤ i → 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a i) L) (a j) := by
  intro i
  induction i using Nat.strong_induction_on with
  | _ i ih =>
    intro j hi hj
    exact hstep i hi (fun k hk hki j' hj' => ih k hki j' hk hj') j hj

theorem p6_gcd_shift_up (x L z : ℕ) (hx : 0 < x) (h : 1 < Nat.gcd (Nat.gcd x L) z) :
    1 < Nat.gcd (x + L) z := by
  have hpos : 0 < Nat.gcd (x + L) z :=
    Nat.pos_of_dvd_of_pos (Nat.gcd_dvd_left _ _) (by omega)
  have hd : Nat.gcd x L ∣ x + L :=
    dvd_add (Nat.gcd_dvd_left x L) (Nat.gcd_dvd_right x L)
  have h2 : Nat.gcd (Nat.gcd x L) z ∣ Nat.gcd (x + L) z :=
    Nat.dvd_gcd (dvd_trans (Nat.gcd_dvd_left _ _) hd) (Nat.gcd_dvd_right _ _)
  exact lt_of_lt_of_le h (Nat.le_of_dvd hpos h2)

theorem p6_gcd_shift_down (x L z : ℕ) (hx : 0 < x)
    (h : 1 < Nat.gcd (Nat.gcd (x + L) L) z) :
    1 < Nat.gcd x z := by
  obtain ⟨p, hp, hpd⟩ := Nat.exists_prime_and_dvd
    (show Nat.gcd (Nat.gcd (x + L) L) z ≠ 1 from ne_of_gt h)
  have hpg : p ∣ Nat.gcd (x + L) L := Dvd.dvd.trans hpd (Nat.gcd_dvd_left _ _)
  have hpz : p ∣ z := Dvd.dvd.trans hpd (Nat.gcd_dvd_right _ _)
  have hxL : p ∣ x + L := Dvd.dvd.trans hpg (Nat.gcd_dvd_left _ _)
  have hL : p ∣ L := Dvd.dvd.trans hpg (Nat.gcd_dvd_right _ _)
  have hpx : p ∣ x := by
    first
    | exact (Nat.dvd_add_left hL).1 hxL
    | exact (Nat.dvd_add_iff_left hL).2 hxL
    | (obtain ⟨u, hu⟩ := hxL
       obtain ⟨v, hv⟩ := hL
       refine ⟨u - v, ?_⟩
       first
       | (rw [Nat.mul_sub]; omega)
       | (rw [Nat.mul_sub_left_distrib]; omega))
  have hpos : 0 < Nat.gcd x z := Nat.gcd_pos_of_pos_left _ hx
  exact lt_of_lt_of_le hp.one_lt (Nat.le_of_dvd hpos (Nat.dvd_gcd hpx hpz))

theorem p6_shift_up (a : ℕ → ℕ) (L : ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (hfirst : ∀ n, 1 ≤ n → a 1 ≤ a n)
    (hkey : ∀ i j, 1 ≤ i → 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a i) L) (a j))
    (hmem : ∀ x, a 1 ≤ x → (∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) →
      ∃ n, 1 ≤ n ∧ a n = x) :
    ∀ n, 1 ≤ n → ∃ k, 1 ≤ k ∧ a k = a n + L := by
  intro n hn
  have h2 := hfirst n hn
  have h3 := h1 n hn
  apply hmem (a n + L) (by omega)
  intro i hi _
  exact p6_gcd_shift_up (a n) L (a i) (by omega) (hkey n i hn hi)

theorem p6_shift_down (a : ℕ → ℕ) (L : ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (hkey : ∀ i j, 1 ≤ i → 1 ≤ j → 1 < Nat.gcd (Nat.gcd (a i) L) (a j))
    (hmem : ∀ x, a 1 ≤ x → (∀ i, 1 ≤ i → a i < x → 1 < Nat.gcd x (a i)) →
      ∃ n, 1 ≤ n ∧ a n = x) :
    ∀ x k, a 1 ≤ x → 1 ≤ k → a k = x + L → ∃ n, 1 ≤ n ∧ a n = x := by
  intro x k hx hk hak
  have h0 := h1 1 le_rfl
  have hxpos : 0 < x := by omega
  apply hmem x hx
  intro i hi _
  have h := hkey k i hk hi
  rw [hak] at h
  exact p6_gcd_shift_down x L (a i) hxpos h

theorem p6_first_shift (a : ℕ → ℕ)
    (hrefl : ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j)
    (L : ℕ) (hL : 0 < L) (k : ℕ) (hk : 1 ≤ k) (h : a k = a 1 + L) :
    ∃ T, 0 < T ∧ a (1 + T) = a 1 + L := by
  have h2 : 1 < k := hrefl 1 k le_rfl hk (by omega)
  refine ⟨k - 1, by omega, ?_⟩
  have h3 : 1 + (k - 1) = k := by omega
  rw [h3]
  exact h

theorem p6_next_le (a : ℕ → ℕ) (L : ℕ)
    (hmono : ∀ i j, 1 ≤ i → i < j → a i < a j)
    (hrefl : ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j)
    (hup : ∀ n, 1 ≤ n → ∃ k, 1 ≤ k ∧ a k = a n + L)
    (T n : ℕ) (hn : 1 ≤ n) (hs : a (n + T) = a n + L) :
    a (n + T + 1) ≤ a (n + 1) + L := by
  obtain ⟨k, hk, hka⟩ := hup (n + 1) (by omega)
  have h1 := hmono n (n + 1) hn (by omega)
  have h2 := hrefl (n + T) k (by omega) hk (by omega)
  rcases Nat.lt_or_ge (n + T + 1) k with h | h
  · have h3 := hmono (n + T + 1) k (by omega) h
    omega
  · have h3 : n + T + 1 = k := by omega
    rw [h3]
    exact le_of_eq hka

theorem p6_next_ge (a : ℕ → ℕ) (L : ℕ)
    (hmono : ∀ i j, 1 ≤ i → i < j → a i < a j)
    (hrefl : ∀ i j, 1 ≤ i → 1 ≤ j → a i < a j → i < j)
    (hfirst : ∀ n, 1 ≤ n → a 1 ≤ a n)
    (hdown : ∀ x k, a 1 ≤ x → 1 ≤ k → a k = x + L → ∃ n, 1 ≤ n ∧ a n = x)
    (T n : ℕ) (hn : 1 ≤ n) (hs : a (n + T) = a n + L) :
    a (n + 1) + L ≤ a (n + T + 1) := by
  have h2 := hmono (n + T) (n + T + 1) (by omega) (by omega)
  have h3 := hfirst n hn
  obtain ⟨m, hm, hmx⟩ := hdown (a (n + T + 1) - L) (n + T + 1) (by omega) (by omega) (by omega)
  have h4 : n < m := hrefl n m hn hm (by omega)
  rcases Nat.lt_or_ge (n + 1) m with h5 | h5
  · have h6 := hmono (n + 1) m (by omega) h5
    omega
  · have h6 : m = n + 1 := by omega
    rw [h6] at hmx
    omega

theorem p6_shift_all (a : ℕ → ℕ) (T L : ℕ) (hbase : a (1 + T) = a 1 + L)
    (hstep : ∀ n, 1 ≤ n → a (n + T) = a n + L → a (n + T + 1) = a (n + 1) + L) :
    ∀ n, 1 ≤ n → a (n + T) = a n + L := by
  intro n hn
  induction n with
  | zero => omega
  | succ n ih =>
    by_cases h : n = 0
    · subst h
      first
      | exact hbase
      | simpa using hbase
    · have hn' : 1 ≤ n := by omega
      have h2 := hstep n hn' (ih hn')
      have e : n + 1 + T = n + T + 1 := by omega
      rw [e]
      exact h2

/-- Main statement: the sequence satisfies a (n + T) = a n + L for all positive n. -/
theorem goal (a : ℕ → ℕ) (h1 : ∀ n, 1 ≤ n → 1 < a n)
    (h : ∀ n, 1 ≤ n →
      IsLeast {m : ℕ | a n < m ∧ ∀ i, 1 ≤ i → i ≤ n → 1 < Nat.gcd m (a i)} (a (n + 1))) :
    ∃ T L : ℕ, 0 < T ∧ 0 < L ∧ ∀ n, 1 ≤ n → a (n + T) = a n + L := by
  have hlt : ∀ n, 1 ≤ n → a n < a (n + 1) := fun n hn => (h n hn).1.1
  have hgcd : ∀ n, 1 ≤ n → ∀ i, 1 ≤ i → i ≤ n → 1 < Nat.gcd (a (n + 1)) (a i) :=
    fun n hn => (h n hn).1.2
  have hmin : ∀ n, 1 ≤ n → ∀ m, a n < m →
      (∀ i, 1 ≤ i → i ≤ n → 1 < Nat.gcd m (a i)) → a (n + 1) ≤ m :=
    fun n hn m hm H => (h n hn).2 ⟨hm, H⟩
  have hmono := p6_seq_lt a hlt
  have hrefl := p6_seq_lt_reflect a hmono
  have hfirst := p6_seq_first_le a hmono
  have hpair := p6_gcd_pair a h1 (p6_gcd_of_lt a hgcd)
  have hmem := p6_mem_of_gcd a hlt hmono hmin
  have hkey := p6_key_all a (Nat.factorial (a 1))
    (fun i hi IH => p6_key_step a h1 hpair hrefl hmem i hi IH)
  have hup := p6_shift_up a (Nat.factorial (a 1)) h1 hfirst hkey hmem
  have hdown := p6_shift_down a (Nat.factorial (a 1)) h1 hkey hmem
  obtain ⟨k, hk, hk'⟩ := hup 1 le_rfl
  obtain ⟨T, hT, hT'⟩ :=
    p6_first_shift a hrefl (Nat.factorial (a 1)) (Nat.factorial_pos _) k hk hk'
  exact ⟨T, Nat.factorial (a 1), hT, Nat.factorial_pos _,
    p6_shift_all a T (Nat.factorial (a 1)) hT' (fun n hn hs =>
      le_antisymm
        (p6_next_le a (Nat.factorial (a 1)) hmono hrefl hup T n hn hs)
        (p6_next_ge a (Nat.factorial (a 1)) hmono hrefl hfirst hdown T n hn hs))⟩

#print axioms goal
