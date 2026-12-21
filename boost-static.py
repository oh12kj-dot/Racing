from pathlib import Path
p=Path('tools/ue_build/render_race_speech.py')
s=p.read_text(encoding='utf-8')
a=s.index('    band =',s.index('def squelch'))
b=s.index('\ndef gap',a)
s=s[:a]+'''    band = (1-np.exp(-(f/780)**2))*np.exp(-(f/3600)**4)
    hiss = np.fft.irfft(np.fft.rfft(white)*band, n)
    t = np.linspace(0,1,n)
    # Raise the short, bright squelch itself, not the engineer or driver.
    ripple=1.+.25*np.sin(2*np.pi*(3.5 if tail else 5.)*t+.4)
    envelope=np.minimum(t*23,1.)*(1.-t)**(1.05 if tail else .64)*ripple
    y=hiss*envelope
    y *= (.205 if tail else .197)/max(np.sqrt(np.mean(y*y)),1e-6)
    # Gentle peak control keeps the burst clear without a full-scale click.
    return (.57*np.tanh(y/.57)).astype("float32")
''' +s[b:]
s=s.replace('.071+(.012*(i%3))','.105+(.007*(i%3))').replace('.100+(.013*(j%2))','.122+(.012*(j%2))')
p.write_text(s,encoding='utf-8',newline='\n')

