//! Big integers for the tests' second implementation of §7.3's arithmetic (design §15.4): plain
//! schoolbook numbers of any size, sharing no code with `tempo.rs`, so a sample number they
//! agree on is not the `i128` arithmetic agreeing with itself.

use std::cmp::Ordering;

/// A non-negative integer: little-endian base-2^32 digits, no trailing zeros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Big(Vec<u32>);

impl Big {
    pub fn zero() -> Big {
        Big(Vec::new())
    }

    pub fn from_u128(mut x: u128) -> Big {
        let mut d = Vec::new();
        while x != 0 {
            d.push(x as u32);
            x >>= 32;
        }
        Big(d)
    }

    fn trim(mut self) -> Big {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }

    pub fn add(&self, o: &Big) -> Big {
        let mut out = Vec::new();
        let mut carry = 0_u64;
        for i in 0..self.0.len().max(o.0.len()) {
            let s = u64::from(*self.0.get(i).unwrap_or(&0))
                + u64::from(*o.0.get(i).unwrap_or(&0))
                + carry;
            out.push(s as u32);
            carry = s >> 32;
        }
        out.push(carry as u32);
        Big(out).trim()
    }

    /// `self − o`, for `self ≥ o`.
    pub fn sub(&self, o: &Big) -> Big {
        assert!(*self >= *o, "a big subtraction below zero");
        let mut out = Vec::new();
        let mut borrow = 0_i64;
        for (i, &d) in self.0.iter().enumerate() {
            let mut s = i64::from(d) - i64::from(*o.0.get(i).unwrap_or(&0)) - borrow;
            borrow = 0;
            if s < 0 {
                s += 1 << 32;
                borrow = 1;
            }
            out.push(s as u32);
        }
        Big(out).trim()
    }

    pub fn mul(&self, o: &Big) -> Big {
        let mut out = vec![0_u64; self.0.len() + o.0.len() + 1];
        for (i, &a) in self.0.iter().enumerate() {
            let mut carry = 0_u64;
            for (j, &b) in o.0.iter().enumerate() {
                let t = out[i + j] + u64::from(a) * u64::from(b) + carry;
                out[i + j] = t & 0xffff_ffff;
                carry = t >> 32;
            }
            let mut k = i + o.0.len();
            while carry != 0 {
                let t = out[k] + carry;
                out[k] = t & 0xffff_ffff;
                carry = t >> 32;
                k += 1;
            }
        }
        Big(out.into_iter().map(|x| x as u32).collect()).trim()
    }

    fn bits(&self) -> usize {
        self.0.len() * 32
    }

    fn bit(&self, i: usize) -> bool {
        self.0.get(i / 32).is_some_and(|d| d >> (i % 32) & 1 == 1)
    }

    fn double_plus(&self, bit: bool) -> Big {
        self.add(self).add(&Big::from_u128(u128::from(bit)))
    }

    /// `(self / o, self % o)`, bit by bit; `o` is not zero.
    pub fn divmod(&self, o: &Big) -> (Big, Big) {
        assert!(*o != Big::zero(), "a big division by zero");
        let mut q = Big::zero();
        let mut r = Big::zero();
        for i in (0..self.bits()).rev() {
            r = r.double_plus(self.bit(i));
            let fits = r >= *o;
            if fits {
                r = r.sub(o);
            }
            q = q.double_plus(fits);
        }
        (q, r)
    }

    /// As an `i128`, when it fits.
    pub fn to_i128(&self) -> Option<i128> {
        if self.0.len() > 4 {
            return None;
        }
        let mut x: u128 = 0;
        for &d in self.0.iter().rev() {
            x = (x << 32) | u128::from(d);
        }
        i128::try_from(x).ok()
    }
}

impl Ord for Big {
    fn cmp(&self, o: &Big) -> Ordering {
        self.0
            .len()
            .cmp(&o.0.len())
            .then_with(|| self.0.iter().rev().cmp(o.0.iter().rev()))
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, o: &Big) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// `floor((2 × n × rate + d) / (2 × d))` for a signed `n` and `d` above 0, in big integers:
/// §7.3's `samples`, written again.
pub fn samples(negative: bool, n: &Big, d: &Big, rate: u32) -> i128 {
    let two_n_rate = n.mul(&Big::from_u128(2 * u128::from(rate)));
    let two_d = d.add(d);
    if !negative {
        let (q, _) = two_n_rate.add(d).divmod(&two_d);
        return q.to_i128().expect("a sample number fits");
    }
    // (d − 2·n·rate) / 2d, a floor: when 2·n·rate ≤ d it is 0 (the value is in [0, 1/2]).
    if two_n_rate <= *d {
        return 0;
    }
    // −m / 2d with m = 2·n·rate − d > 0: the floor is −ceil(m / 2d).
    let m = two_n_rate.sub(d);
    let (q, r) = m.divmod(&two_d);
    let ceil = if r == Big::zero() {
        q
    } else {
        q.add(&Big::from_u128(1))
    };
    -ceil.to_i128().expect("a sample number fits")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_arithmetic_matches_u128_where_it_fits() {
        let a = Big::from_u128(0xdead_beef_1234_5678_9abc);
        let b = Big::from_u128(0x1_0000_0001);
        assert_eq!(
            a.mul(&b).to_i128(),
            Some(0xdead_beef_1234_5678_9abc * 0x1_0000_0001)
        );
        let (q, r) = a.divmod(&b);
        assert_eq!(
            q.to_i128(),
            Some(0xdead_beef_1234_5678_9abc / 0x1_0000_0001)
        );
        assert_eq!(
            r.to_i128(),
            Some(0xdead_beef_1234_5678_9abc % 0x1_0000_0001)
        );
        assert_eq!(a.sub(&a), Big::zero());
        assert!(a > b);
        // Past 128 bits and back.
        let huge = a.mul(&a).mul(&a);
        assert_eq!(huge.divmod(&a).0.divmod(&a).0, a);
    }

    #[test]
    fn big_samples_round_half_up_and_floor() {
        let one = Big::from_u128(1);
        // 1/2 a sample at rate 1 → 1; −1/2 → 0; −3/4 → −1.
        assert_eq!(samples(false, &one, &Big::from_u128(2), 1), 1);
        assert_eq!(samples(true, &one, &Big::from_u128(2), 1), 0);
        assert_eq!(samples(true, &Big::from_u128(3), &Big::from_u128(4), 1), -1);
    }
}
