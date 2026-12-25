//! CMA-ES: Hansen, "The CMA Evolution Strategy: A Tutorial" (2016), figure 6 and table 1, with the
//! negative weights, and the box handled by a penalty as in its appendix B.5. The names of the
//! numbers are the tutorial's.

use super::dsp::{mean, median};
use ascmearc_simulation::rng::Rng;

/// A number drawn evenly between 0 and 1, neither of them.
pub(super) fn unit(rng: &mut Rng) -> f64 {
    (f64::from(rng.next_u32()) + 0.5) / 4_294_967_296.0
}

/// A normal number (Box and Muller).
fn normal(rng: &mut Rng) -> f64 {
    let turn = std::f64::consts::TAU * unit(rng);
    (-2.0 * unit(rng).ln()).sqrt() * turn.cos()
}

type Matrix = Vec<Vec<f64>>;

/// A search over the box 0 to 1 in every number.
pub(super) struct Cma {
    pub(super) mean: Vec<f64>,
    sigma: f64,
    /// Of recombination, best first; below zero past the better half.
    weights: Vec<f64>,
    mu_eff: f64,
    c_sigma: f64,
    d_sigma: f64,
    c_c: f64,
    c_1: f64,
    c_mu: f64,
    /// The length a normal vector of so many numbers has.
    chi: f64,
    p_sigma: Vec<f64>,
    p_c: Vec<f64>,
    c: Matrix,
    /// The axes of `c`, a column each, and their lengths.
    b: Matrix,
    d: Vec<f64>,
    rounds: i32,
    /// The penalty of each number out of the box, and the scores' spread in the last rounds.
    gamma: Vec<f64>,
    spreads: Vec<f64>,
}

impl Cma {
    pub(super) fn new(mean: Vec<f64>, sigma: f64, crowd: usize) -> Cma {
        let n = mean.len();
        let (dim, half) = (n as f64, crowd / 2);
        let raw = |i: usize| ((crowd as f64 + 1.0) / 2.0).ln() - (i as f64 + 1.0).ln();
        let sums = |range: std::ops::Range<usize>| {
            let (sum, squares) = range
                .map(raw)
                .fold((0.0, 0.0), |(s, q), w| (s + w, q + w * w));
            (sum, sum * sum / squares)
        };
        let ((plus, mu_eff), (minus, mu_minus)) = (sums(0..half), sums(half..crowd));
        let c_sigma = (mu_eff + 2.0) / (dim + mu_eff + 5.0);
        let c_c = (4.0 + mu_eff / dim) / (dim + 4.0 + 2.0 * mu_eff / dim);
        let c_1 = 2.0 / ((dim + 1.3).powi(2) + mu_eff);
        let c_mu = (2.0 * (0.25 + mu_eff + 1.0 / mu_eff - 2.0) / ((dim + 2.0).powi(2) + mu_eff))
            .min(1.0 - c_1);
        let least = (1.0 + c_1 / c_mu)
            .min(1.0 + 2.0 * mu_minus / (mu_eff + 2.0))
            .min((1.0 - c_1 - c_mu) / (dim * c_mu));
        let weigh = |i| {
            let w = raw(i);
            if w >= 0.0 {
                w / plus
            } else {
                least * w / minus.abs()
            }
        };
        let one: Matrix = (0..n)
            .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
            .collect();
        Cma {
            sigma,
            weights: (0..crowd).map(weigh).collect(),
            mu_eff,
            c_sigma,
            d_sigma: 1.0 + 2.0 * (((mu_eff - 1.0) / (dim + 1.0)).sqrt() - 1.0).max(0.0) + c_sigma,
            c_c,
            c_1,
            c_mu,
            chi: dim.sqrt() * (1.0 - 1.0 / (4.0 * dim) + 1.0 / (21.0 * dim * dim)),
            p_sigma: vec![0.0; n],
            p_c: vec![0.0; n],
            c: one.clone(),
            b: one,
            d: vec![1.0; n],
            rounds: 0,
            gamma: vec![0.0; n],
            spreads: Vec::new(),
            mean,
        }
    }

    pub(super) fn crowd(&self) -> usize {
        self.weights.len()
    }

    /// The longest axis of what is drawn now: under it nothing moves.
    pub(super) fn step(&self) -> f64 {
        self.sigma * self.d.iter().copied().fold(0.0, f64::max)
    }

    /// The next crowd, not held to the box: what is tried is each number brought back into it.
    pub(super) fn ask(&self, rng: &mut Rng) -> Vec<Vec<f64>> {
        let n = self.mean.len();
        let one = |_| {
            let z: Vec<f64> = self.d.iter().map(|d| d * normal(rng)).collect();
            let step = |i: usize| (0..n).map(|j| self.b[i][j] * z[j]).sum::<f64>();
            (0..n)
                .map(|i| self.mean[i] + self.sigma * step(i))
                .collect()
        };
        (0..self.crowd()).map(one).collect()
    }

    /// The crowd's scores, less is better: `scores` of each brought back into the box.
    pub(super) fn tell(&mut self, crowd: &[Vec<f64>], scores: &[f64]) {
        let n = self.mean.len();
        let scores = self.punish(crowd, scores);
        let mut order: Vec<usize> = (0..crowd.len()).collect();
        order.sort_by(|a, b| scores[*a].total_cmp(&scores[*b]));
        let steps: Vec<Vec<f64>> = order
            .iter()
            .map(|k| {
                let each = crowd[*k].iter().zip(&self.mean);
                each.map(|(x, m)| (x - m) / self.sigma).collect()
            })
            .collect();
        let step = |i: usize| {
            let better = self.weights.iter().zip(&steps).filter(|(w, _)| **w > 0.0);
            better.map(|(w, y)| w * y[i]).sum::<f64>()
        };
        let middle: Vec<f64> = (0..n).map(step).collect();
        for (m, y) in self.mean.iter_mut().zip(&middle) {
            *m += self.sigma * y;
        }
        // `y` with the covariance taken out of it.
        let whiten = |y: &[f64]| -> Vec<f64> {
            let along = |j: usize| (0..n).map(|i| self.b[i][j] * y[i]).sum::<f64>() / self.d[j];
            let z: Vec<f64> = (0..n).map(along).collect();
            (0..n)
                .map(|i| (0..n).map(|j| self.b[i][j] * z[j]).sum())
                .collect()
        };
        let white = whiten(&middle);
        let far = |y: &[f64]| whiten(y).iter().map(|x| x * x).sum::<f64>();
        let weights: Vec<f64> = self
            .weights
            .iter()
            .zip(&steps)
            .map(|(w, y)| {
                if *w < 0.0 {
                    w * n as f64 / far(y).max(1e-12)
                } else {
                    *w
                }
            })
            .collect();
        self.rounds += 1;
        let keep = (self.c_sigma * (2.0 - self.c_sigma) * self.mu_eff).sqrt();
        for (p, z) in self.p_sigma.iter_mut().zip(white) {
            *p = (1.0 - self.c_sigma) * *p + keep * z;
        }
        let length = self.p_sigma.iter().map(|p| p * p).sum::<f64>().sqrt();
        let grown = (1.0 - (1.0 - self.c_sigma).powi(2 * self.rounds)).sqrt();
        let calm = length / grown < (1.4 + 2.0 / (n as f64 + 1.0)) * self.chi;
        let h = f64::from(u8::from(calm));
        let keep = h * (self.c_c * (2.0 - self.c_c) * self.mu_eff).sqrt();
        for (p, y) in self.p_c.iter_mut().zip(&middle) {
            *p = (1.0 - self.c_c) * *p + keep * y;
        }
        let lost = (1.0 - h) * self.c_c * (2.0 - self.c_c);
        let all: f64 = self.weights.iter().sum();
        let old = 1.0 + self.c_1 * lost - self.c_1 - self.c_mu * all;
        for i in 0..n {
            for j in 0..=i {
                let rank: f64 = weights
                    .iter()
                    .zip(&steps)
                    .map(|(w, y)| w * y[i] * y[j])
                    .sum();
                let to =
                    old * self.c[i][j] + self.c_1 * self.p_c[i] * self.p_c[j] + self.c_mu * rank;
                (self.c[i][j], self.c[j][i]) = (to, to);
            }
        }
        self.sigma *= ((self.c_sigma / self.d_sigma) * (length / self.chi - 1.0))
            .min(1.0)
            .exp();
        let (lengths, axes) = eigen(&self.c);
        self.d = lengths.iter().map(|l| l.max(1e-20).sqrt()).collect();
        self.b = axes;
    }

    /// The scores with what each number out of the box costs (B.5).
    fn punish(&mut self, crowd: &[Vec<f64>], scores: &[f64]) -> Vec<f64> {
        let n = self.mean.len();
        let mut sorted = scores.to_vec();
        sorted.sort_by(f64::total_cmp);
        let quarter = |k: usize| sorted[k * (sorted.len() - 1) / 4];
        let logs: Vec<f64> = (0..n).map(|i| self.c[i][i].ln()).collect();
        let typical = self.sigma.powi(2) * mean(&logs).exp();
        self.spreads.push((quarter(3) - quarter(1)) / typical);
        let kept = self.spreads.len().saturating_sub(20 + 3 * n / self.crowd());
        self.spreads.drain(..kept);
        let out = |x: f64| (x - x.clamp(0.0, 1.0)).abs();
        if self.mean.iter().any(|m| out(*m) > 0.0) {
            let usual = median(&self.spreads);
            for (gamma, (m, i)) in self.gamma.iter_mut().zip(self.mean.iter().zip(0..)) {
                if *gamma == 0.0 {
                    *gamma = 2.0 * usual;
                }
                let own: f64 = self.c[i][i];
                let far =
                    3.0 * self.sigma * own.sqrt() * ((n as f64).sqrt() / self.mu_eff).max(1.0);
                if out(*m) > far {
                    *gamma *= 1.1_f64.powf((self.mu_eff / (10.0 * n as f64)).max(1.0));
                }
            }
        }
        let cost = |x: &Vec<f64>| {
            let each = x.iter().zip(&self.gamma).zip(&logs);
            let all = each.map(|((x, g), l)| g * out(*x).powi(2) / (0.9 * (l - mean(&logs))).exp());
            all.sum::<f64>() / n as f64
        };
        crowd.iter().zip(scores).map(|(x, s)| s + cost(x)).collect()
    }
}

/// The eigenvalues of a symmetric matrix and its axes, a column each (Jacobi's rotations).
fn eigen(a: &Matrix) -> (Vec<f64>, Matrix) {
    let n = a.len();
    let mut a = a.clone();
    let mut v: Matrix = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    let whole: f64 = a.iter().flatten().map(|x| x * x).sum();
    for _ in 0..30 {
        let off: f64 = (0..n)
            .map(|i| a[i][..i].iter().map(|x| x * x).sum::<f64>())
            .sum();
        if off <= 1e-22 * whole {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in &mut a {
                    (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
                }
                for k in 0..n {
                    let (x, y) = (a[p][k], a[q][k]);
                    (a[p][k], a[q][k]) = (c * x - s * y, s * x + c * y);
                }
                for row in &mut v {
                    (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
                }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rounds until `cost` is under `goal`, from 0.8 in each of 8 numbers.
    fn rounds(cost: impl Fn(&[f64]) -> f64, goal: f64) -> usize {
        let mut cma = Cma::new(vec![0.8; 8], 0.2, 16);
        let mut rng = Rng::stream(1, "cma");
        for round in 0..2000 {
            let crowd = cma.ask(&mut rng);
            let held = |x: &Vec<f64>| x.iter().map(|x| x.clamp(0.0, 1.0)).collect::<Vec<f64>>();
            let scores: Vec<f64> = crowd.iter().map(|x| cost(&held(x))).collect();
            if scores.iter().any(|s| *s < goal) {
                return round;
            }
            cma.tell(&crowd, &scores);
        }
        panic!("not found")
    }

    #[test]
    fn a_long_turned_valley_is_learned() {
        // A narrow valley a thousand times as long as wide, across all the numbers.
        let cost = |x: &[f64]| {
            let along: f64 = x.iter().map(|x| x - 0.4).sum();
            let across: f64 = x.windows(2).map(|w| (w[0] - w[1]).powi(2)).sum();
            along * along + 1e6 * across
        };
        assert!(rounds(cost, 1e-8) < 600);
    }

    #[test]
    fn the_best_at_an_edge_is_found() {
        let cost = |x: &[f64]| x.iter().map(|x| (x + 0.3).powi(2)).sum::<f64>() - 8.0 * 0.09;
        assert!(rounds(cost, 1e-3) < 600);
    }

    #[test]
    fn the_axes_make_the_matrix_again() {
        let a: Matrix = (0..5)
            .map(|i| {
                (0..5)
                    .map(|j| 1.0 / f64::from(i + j + 1) + f64::from(u8::from(i == j)))
                    .collect()
            })
            .collect();
        let (l, v) = eigen(&a);
        for i in 0..5 {
            for j in 0..5 {
                let made: f64 = (0..5).map(|k| v[i][k] * l[k] * v[j][k]).sum();
                assert!((made - a[i][j]).abs() < 1e-9);
            }
        }
    }
}
