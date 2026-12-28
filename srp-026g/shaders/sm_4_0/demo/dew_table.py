#!/usr/bin/env python3
"""Build the small water-sphere table for dew.ps. Only NumPy is needed.

Rows are droplet radii in micrometres. Columns concentrate samples near
forward and backward scattering, where there are fine angular features even for very small drops.
RGB is logarithmic radiance relative to an isotropic phase function and A is
the signed linear polarization response remapped to [0,1]. No image inputs.
"""
import math
import sys
from pathlib import Path

import numpy as np

WIDTH, HEIGHT = 320, 16
MINIMUM, MAXIMUM = 1.65, 9.0


def water(nm, temperature=293.15, density=998.2):
    """IAPWS R9-97 Eq. 1. Wavelength in nm, temperature K, density kg/m^3."""
    t, r, w = temperature / 273.15, density * 0.001, (nm / 589)**2
    a = (0.244257733 + 0.00974634476*r - 0.00373234996*t + 0.000268678472*w*t
         + 0.00158920570/w + 0.00245934259/(w - 0.2292020**2)
         + 0.900704920/(w - 5.432937**2) - 0.0166626219*r*r)
    return np.sqrt((1 + 2*r*a)/(1 - r*a))


def observer(nm):
    """Wyman, Sloan and Shirley, JCGT 2013, Eq. 4 and Table 1, 1931 observer."""
    def basis(weight, centre, left, right):
        d = (nm - centre)*np.where(nm < centre, left, right)
        return weight*np.exp(-0.5*d*d)
    return np.stack((
        basis(.362, 442, .0624, .0374) + basis(1.056, 599.8, .0264, .0323) - basis(.065, 501.1, .0490, .0382),
        basis(.821, 568.8, .0213, .0247) + basis(.286, 530.9, .0613, .0322),
        basis(1.217, 437, .0845, .0278) + basis(.681, 459, .0385, .0725),
    ), axis=-1)


def partial_waves(x, m):
    """Regular and outgoing Riccati-Bessel functions and the internal
    logarithmic derivative. Wiscombe 1980, sections II and V. All arguments
    here are real. Use downward recursion with extra terms for the derivative.
    """
    x, m = np.broadcast_arrays(np.atleast_1d(x), np.atleast_1d(m))
    count = np.ceil(x + 4.05*np.cbrt(x) + 2).astype(int)
    n = int(count.max())
    deriv = np.zeros((n + 1, x.size))
    z = x*m
    d = 0
    for i in range(math.ceil(z.max()) + 50, 1, -1):
        a = i/z
        d = a - 1/(a + d)
        if i <= n + 1:
            deriv[i-1] = d
    coef = np.zeros((2, x.size, n), dtype=complex)
    psi0, psi = np.sin(x), np.sin(x)/x - np.cos(x)
    xi0, xi = psi0 - 1j*np.cos(x), psi - 1j*(np.cos(x)/x + np.sin(x))
    for i in range(1, n + 1):
        a = np.array([deriv[i]/m, deriv[i]*m]) + i/x
        coef[:, :, i-1] = np.where(i <= count, (a*psi - psi0)/(a*xi - xi0), 0)
        # Finished columns must not continue the unstable upward recurrence.
        scale = np.where(i < count, (2*i + 1)/x, 0)
        psi0, psi = psi, scale*psi - psi0
        xi0, xi = xi, scale*xi - xi0
    return coef


def scatter(x, m, mu):
    """Unpolarized intensity, linear Stokes difference and Q_sca.
    Wiscombe Eqs. 1b, 1d and 1e. Both angular outputs are divided by
    the integrated cross section and multiplied by 4 pi.
    """
    a, b = partial_waves(x, m)
    n = np.arange(1, a.shape[1] + 1)
    terms = 2*n + 1
    sigma = (np.abs(a)**2 + np.abs(b)**2) @ terms
    weights = terms/(n*(n + 1))
    pi, tau = np.empty((2, n.size, mu.size))
    prev, this = np.zeros_like(mu), np.ones_like(mu)
    for i in n:
        u = mu*this
        v = u - prev
        pi[i-1] = this
        tau[i-1] = i*v - prev
        prev, this = this, u + ((i + 1)/i)*v
    plus = ((a + b)*weights) @ (pi + tau)
    minus = ((a - b)*weights) @ (pi - tau)
    h = np.abs(plus + minus)**2/4
    v = np.abs(plus - minus)**2/4
    return (h + v)/sigma[:, None], (h - v)/sigma[:, None], 2*sigma/x**2


def row(radius, mu):
    # A narrow distribution avoids single-radius resonances. Integrate the
    # cross sections, not an unweighted mean of normalized phase functions.
    nm = np.arange(380., 781., 5)
    delta = np.linspace(-2.25, 2.25, 7)
    r = radius*(1 + 0.027*delta[:, None])
    x = 2000*np.pi*r/nm
    I, Q, efficiency = scatter(x.ravel(), np.tile(water(nm), delta.size), mu)
    energy = efficiency.reshape(x.shape)*r*r*np.exp(-0.5*delta[:, None]**2)
    # Equal power per wavelength with the integrated white balanced to RGB 1.
    cie = observer(nm)
    rgb = cie @ np.array([[3.2406, -1.5372, -0.4986], [-.9689, 1.8758, .0415], [.0557, -.2040, 1.0570]]).T
    rgb_weights = (energy[:, :, None]*rgb).reshape(-1, 3)
    rgb_linear = (I.T @ rgb_weights)/rgb_weights.sum(axis=0)
    y = (energy*cie[:, 1]).ravel()
    polar = (y @ Q)/(y @ I)
    return np.column_stack((np.log2(1 + 8*np.maximum(rgb_linear, 0))/17, 0.5 + 0.5*polar))


def verify():
    # Normalization of the angular series by Gauss-Legendre quadrature
    # and the extinction equality for a non-absorbing sphere.
    mu, weights = np.polynomial.legendre.leggauss(192)
    x = np.array([0.01, 4.5, 28.0, 77.0, 145.0])
    index = 1.334
    phase, _, q = scatter(x, index, mu)
    a, b = partial_waves(x, index)
    extinct = 2*((a+b).real @ (2*np.arange(a.shape[1]) + 3))/x**2
    np.testing.assert_allclose(q, extinct, rtol=2e-12)
    np.testing.assert_allclose(phase @ weights, 2., rtol=1e-8)
    np.testing.assert_allclose(phase[0], .75*(1+mu**2), rtol=7e-5)
    np.testing.assert_allclose(water(589., 273.15, 999.84), 1.334344, atol=2e-6)


def make():
    verify()
    u = np.linspace(0, 1, WIDTH)
    mu = -np.cos(np.pi*u**2/(u**2 + (1-u)**2))
    values = np.stack([row(r, mu) for r in np.linspace(MINIMUM, MAXIMUM, HEIGHT)])
    assert np.isfinite(values).all() and values.min() >= -1e-9 and values.max() <= 1 + 1e-9
    return np.rint(255*values).astype(np.uint8)


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit("usage: dew_table.py <path to dew.rgba>")
    Path(sys.argv[1]).write_bytes(make().tobytes())
