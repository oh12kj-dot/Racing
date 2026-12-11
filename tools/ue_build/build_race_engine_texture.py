"""Build small loopable CC0 GT-race residuals, not baked pass-by effects.

Source: walking.with.microphones, https://freesound.org/s/556039/ (CC0).
Input is the uploader's preview decoded to WAV, or an equivalent 48 kHz
source with the same timing. An optional second WAV stays analysis-only.
"""
import argparse
from pathlib import Path
import numpy as np
from scipy import ndimage, signal
from scipy.io.wavfile import read, write

RATE = 48000
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('recording', type=Path)
parser.add_argument('output', type=Path)
args = parser.parse_args()

def texture(raw, hz, lower, upper, stretches):
    # Suppress the narrow moving harmonics, including the Doppler sweep:
    # the app supplies pitch, load, Doppler and position from the simulation.
    t = np.concatenate([raw[int(a*hz):int(b*hz)] for a,b in stretches])
    f, _, s = signal.stft(t, hz, nperseg=768, noverlap=576)
    median = ndimage.median_filter(abs(s), size=(13,1))
    s *= np.minimum(1., 1.30 * median / np.maximum(abs(s), 1e-10))
    _, x = signal.istft(s, hz, nperseg=768, noverlap=576)
    x = signal.sosfiltfilt(signal.butter(3, [lower, upper], 'bandpass', fs=hz, output='sos'), x)
    power = ndimage.uniform_filter1d(x*x, size=int(.06*hz))
    x /= np.sqrt(np.maximum(power, np.quantile(power,.25)*.71))
    x = np.tanh(x*.61)
    n = hz//8
    mix = (1-np.cos(np.linspace(0,np.pi,n)))/2
    x[:n] = mix*x[:n] + (1-mix)*x[-n:]
    out = x[:-n]
    assert np.isfinite(out).all() and abs(out[0]-out[-1]) < .32
    return (out*.90*32767).astype(np.int16)

fs, pcm = read(args.recording)
assert fs == RATE and len(pcm)/fs > 31
raw = pcm.astype(float)
if raw.ndim>1:
    # Avoid cancellation between fixed-stand mics; all spatialisation is live.
    raw = raw[:,0]
args.output.mkdir(parents=True, exist_ok=True)
for i,(lo,hi,spans) in enumerate([
    (370,2450,[(4.56,5.08),(17.04,17.57),(25.03,25.49)]),
    (650,4350,[(8.08,8.58),(13.61,14.12),(23.76,24.27)]),
    (410,3080,[(6.63,7.06),(20.75,21.22),(26.65,27.23)]),
]):
    write(args.output/f'engine-texture-{i}.wav',RATE,texture(raw,fs,lo,hi,spans))
