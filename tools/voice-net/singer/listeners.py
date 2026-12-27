"""Networks that learn to tell a real voice from ours, and so teach ours what is missing: some hear
the sound folded by a period (HiFi-GAN, arXiv 2010.05646), some its spectrum through three windows
(UnivNet, arXiv 2106.07889). The code is our own."""
import torch
from torch import nn
from torch.nn.functional import leaky_relu, pad
from torch.nn.utils.parametrizations import weight_norm


class Listener(nn.Module):
    def forward(self, x):
        heard = []
        x = self.view(x)
        with torch.autocast("cuda", torch.bfloat16):
            for layer in self.layers:
                x = leaky_relu(layer(x), 0.1)
                heard.append(x)
            return self.last(x).float(), heard


class Folded(Listener):
    def __init__(self, period, wide=(32, 64, 128, 256, 512)):
        super().__init__()
        self.period = period
        ins = (1,) + wide[:-1]
        self.layers = nn.ModuleList(
            weight_norm(nn.Conv2d(a, b, (5, 1), (3, 1), (2, 0))) for a, b in zip(ins, wide))
        self.last = weight_norm(nn.Conv2d(wide[-1], 1, (3, 1), padding=(1, 0)))

    def view(self, x):
        x = pad(x, (0, -x.shape[-1] % self.period))
        return x.view(len(x), 1, -1, self.period)


class Spectral(Listener):
    def __init__(self, size, wide=48):
        super().__init__()
        self.size = size
        self.register_buffer("window", torch.hann_window(size))
        steps = [(1, 2), (2, 2), (1, 2), (2, 2), (1, 2)]
        self.layers = nn.ModuleList(
            weight_norm(nn.Conv2d(2 if k == 0 else wide, wide, (3, 7 if k == 0 else 5), step, (1, 3 if k == 0 else 2)))
            for k, step in enumerate(steps))
        self.last = weight_norm(nn.Conv2d(wide, 1, 3, padding=1))

    def view(self, x):
        s = torch.stft(x, self.size, self.size // 4, window=self.window, return_complex=True) / self.window.sum().sqrt()
        # Compressed, so that what is faint is heard too; its turn kept.
        s = s.abs().clamp(min=1e-5) ** 0.3 * torch.exp(1j * torch.angle(s))
        return torch.stack([s.real, s.imag], 1).transpose(2, 3)


class Listeners(nn.Module):
    def __init__(self):
        super().__init__()
        self.all = nn.ModuleList([Folded(p) for p in (2, 3, 5, 7, 11)] + [Spectral(n) for n in (512, 1024, 2048)])

    @staticmethod
    def level(real, ours):
        """Both as loud as the real one at a fifth of full scale: takes are of any loudness."""
        gain = 0.2 / real.square().mean(-1, keepdim=True).sqrt().clamp(min=1e-3)
        return real * gain, ours * gain

    def teach(self, real, ours):
        real, ours = self.level(real, ours)
        total = 0
        for one in self.all:
            total = total + torch.relu(1 - one(real)[0]).mean() + torch.relu(1 + one(ours)[0]).mean()
        return total / len(self.all)

    def judge(self, real, ours):
        real, ours = self.level(real, ours)
        fool = match = 0
        for one in self.all:
            with torch.no_grad():
                known = one(real)[1]
            said, heard = one(ours)
            fool = fool - said.mean()
            match = match + sum((a - b).float().abs().mean() / b.float().abs().mean().clamp(min=1e-3) for a, b in zip(heard, known)) / len(known)
        return fool / len(self.all), match / len(self.all)
