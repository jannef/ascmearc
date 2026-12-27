"""A small CMA-ES (Hansen, "The CMA Evolution Strategy: A Tutorial", 2016) over the box -1 to 1, whose walls are mirrors."""
import numpy as np


def fold(x):
    x = np.mod(np.asarray(x) + 1, 4)
    return np.where(x > 2, 4 - x, x) - 1


class Cma:
    def __init__(self, mean, sigma, crowd, dice):
        n = len(mean)
        self.mean, self.sigma, self.crowd, self.dice = np.array(mean, float), sigma, crowd, dice
        w = np.log(crowd / 2 + 0.5) - np.log(np.arange(1, crowd // 2 + 1))
        self.w = w / w.sum()
        m = self.mu = 1 / (self.w**2).sum()
        self.cs, self.cc = (m + 2) / (n + m + 5), (4 + m / n) / (n + 4 + 2 * m / n)
        self.c1 = 2 / ((n + 1.3) ** 2 + m)
        self.cm = min(1 - self.c1, 2 * (m - 2 + 1 / m) / ((n + 2) ** 2 + m))
        self.ds = 1 + 2 * max(0, np.sqrt((m - 1) / (n + 1)) - 1) + self.cs
        self.chi = np.sqrt(n) * (1 - 1 / (4 * n) + 1 / (21 * n * n))
        self.ps, self.pc, self.c, self.t = np.zeros(n), np.zeros(n), np.eye(n), 0

    def ask(self):
        d, self.b = np.linalg.eigh(self.c)
        self.d = np.sqrt(np.maximum(d, 1e-20))
        self.y = (self.dice.normal(size=(self.crowd, len(self.mean))) * self.d) @ self.b.T
        return self.mean + self.sigma * self.y

    def tell(self, scores):
        y = self.y[np.argsort(scores)[: len(self.w)]]
        step = self.w @ y
        self.t += 1
        self.mean = self.mean + self.sigma * step
        self.ps = (1 - self.cs) * self.ps + np.sqrt(self.cs * (2 - self.cs) * self.mu) * self.b @ ((self.b.T @ step) / self.d)
        long = np.linalg.norm(self.ps)
        calm = long / np.sqrt(1 - (1 - self.cs) ** (2 * self.t)) < (1.4 + 2 / (len(step) + 1)) * self.chi
        self.pc = (1 - self.cc) * self.pc + calm * np.sqrt(self.cc * (2 - self.cc) * self.mu) * step
        self.c = (1 - self.c1 - self.cm + (1 - calm) * self.c1 * self.cc * (2 - self.cc)) * self.c + self.c1 * np.outer(self.pc, self.pc) + self.cm * (y.T * self.w) @ y
        self.sigma *= np.exp(min(1, self.cs / self.ds * (long / self.chi - 1)))
