"""Run with Python 3, passing the path to the built GUI/CLI executable."""
from pathlib import Path
import base64,hashlib,json,re,subprocess,sys,tempfile
EXE=Path(sys.argv[1]).resolve()
root=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(root))
from muscriptor2sky import core
from types import SimpleNamespace

def run(*cmd,fail=False):
    p=subprocess.run([EXE,*cmd],capture_output=True,timeout=30)
    assert (p.returncode!=0)==fail,(cmd,p.stderr.decode('utf8','replace'))
    return p.stdout.decode('utf8','replace')

def check(d):
    count=0
    for f in sorted((root/'web/tests/fixtures').glob('*.json')):
        doc=json.loads(f.read_text('utf8'))
        src=d/(doc['slug']+'.mid')
        src.write_bytes(base64.b64decode(doc['midiB64']))
        for case in doc['cases']:
            args=[]
            for key,v in case['opts'].items():
                if key=='fileName': continue
                args.append('--'+re.sub('([A-Z])',r'-\1',key).lower())
                if v is not True: args.append(str(v))
            out=d/f'{count}.txt'
            run(src,'-o',out,'--verify',*args,fail='error' in case)
            if 'error' in case:
                assert not out.exists()
            else:
                assert hashlib.sha256(out.read_bytes()).hexdigest()==case['sha256'],(doc['slug'],case['name'])
            count+=1
    print(f'{count} fixture cases passed')
    src=root/'examples/flower-dance/input.mid'
    out=d/'中文 路径.txt'
    log=run(src,'-o',out,'-n','DJ OKAWARI - Flower Dance','--verify')
    assert out.read_bytes()==src.with_name('output.txt').read_bytes()
    assert '1314/1314' in log,log
    assert '起始 80.48 BPM（变速）' in log and '76.36–106.17 BPM' in log,log
    assert 'TXT 时间网格 25 ms/格' in log and '2400 BPM' not in log,log
    print(log)
    # Direct MIDI layout follows beats. TXT layout below deliberately keeps
    # the independent, millisecond-only reference dimensions.
    run(src, '-o', d/'musical.txt', '--png', '--mode', 'both', '--low-drift')
    for name, expected in [('格子谱', (1068,17932)), ('简谱', (708,20605))]:
        header=(d/f'musical_{name}.png').read_bytes()[:24]
        assert (int.from_bytes(header[16:20],'big'),int.from_bytes(header[20:24],'big'))==expected
    fixed=run(src,'-o',d/'fixed.txt','--bpm','120')
    assert '强制恒速 120 BPM' in fixed and '速度范围' not in fixed,fixed
    for r,ppq,dur in [(60,480,.25),(58,960,.5),(0,96,1.25)]:
        dest=d/'反向.mid'
        reverse=run(out,'-o',dest,'--force','--root',str(r),'--ppq',str(ppq),'--note-len',str(dur))
        assert 'TXT 时间网格 25 ms/格' in reverse and 'BPM' not in reverse.splitlines()[0],reverse
        core.sky_to_midi(out,d/'ref.mid',SimpleNamespace(root=r,ppq=ppq,note_len=dur,force=True))
        assert dest.read_bytes()==(d/'ref.mid').read_bytes()
    short=d/'short.txt'
    short.write_text(json.dumps([dict(bpm=12000,songNotes=[dict(time=t,key="1Key0") for t in (0,65,200)])]),encoding='utf8')
    for flags,expected in [([], [65,100,100]), (['--note-ms','115'],[65,115,115]), (['--note-len','0.25'],[1.25]*3)]:
        run(short,'--force',*flags)
        assert [n.dur/96 for n in core.read_midi(d/'short-restored.mid').notes]==expected
    run(short,'--note-len','1','--note-ms','75','--force',fail=True)
    print('Reverse MIDI byte parity and duration controls passed')
    regular=d/'drift.mid'
    events=[(tick,st,60,vel) for i in range(1153)
            for tick,st,vel in [(480*i,144,90),(480*i+1,128,0)]]
    core.write_midi_file(regular,events,480,tempo_us=145631)
    assert '最大偏差 425 ms' in run(regular,'--verify')
    assert '最大偏差 2 ms' in run(regular,'--low-drift','--verify','-o',d/'fit.txt')
    assert len(core.read_sky(d/'fit.txt')[0]['notes'])==1153
    sample=d/'original.mid'
    sample.write_bytes(src.read_bytes())
    run(sample)
    txt=sample.with_suffix('.txt')
    before=txt.read_bytes()
    run(sample,fail=True)
    run(txt,'--force','-o',txt,fail=True)
    assert txt.read_bytes()==before
    run(txt)
    restored=d/'original-restored.mid'
    assert sample.read_bytes()==src.read_bytes() and restored.is_file()
    run(txt,fail=True)
    run(txt,'--force')
    score=d/'layer.txt'
    score.write_text('[{"songNotes":[{"time":0,"key":"1Key0"},{"time":500,"key":"2Key4"}]}]',encoding='utf8')
    run(score)
    assert [n.ch for n in core.read_midi(d/'layer-restored.mid').notes]==[0,1]
    print('Input and output protection, reverse layers passed')
    for opt,val in [('--grid','-0.1'),('--root','104'),('--bpm','0'),('--pitch-level','12')]:
        run(src,opt,val,'-o',d/'bad.txt',fail=True)
    bad=d/'bad.mid'
    for blob in [b'',b'bad data',src.read_bytes()[:128]]:
        bad.write_bytes(blob)
        run(bad,fail=True)
    assert not (d/'bad.txt').exists()
    print('Invalid options and malformed files rejected')
    run(src,'-o',d/'paired.txt','--png')
    assert list(d.glob('paired*.png'))==[d/'paired_格子谱.png']
    run('sky2png',score,'--mode','both')
    assert {p.name for p in d.glob('layer*.png')} == {'layer_格子谱.png','layer_简谱.png'}
    run('sky2png',score,'--mode','both','-o',d/'曲.名.png','--max-rows','1','--cols-per-row','1')
    assert {p.name for p in d.glob('曲.名*.png')} == {
        f'曲.名_{label}-{page}.png' for label in ('格子谱', '简谱') for page in (1, 2)
    }
    for style in ['numbers','keys']:
        png=d/(style+'.png')
        run('sky2png',out,'--mode',style,'-o',png)
        assert list(d.glob(style+'*.png'))==[png]
        header=png.read_bytes()[:24]
        assert (int.from_bytes(header[16:20],'big'),int.from_bytes(header[20:24],'big'))==(
            (1068,18352) if style=='keys' else (708,21343))
        run('sky2png',out,'--mode',style,'--light','--max-rows','8','-o',png)
        pages=list(d.glob(style+'-*.png'))
        assert len(pages)>1 and all(p.read_bytes()[:8]==b'\x89PNG\r\n\x1a\n' for p in pages)
        print(style,len(pages),'pages')
if __name__=='__main__':
    with tempfile.TemporaryDirectory() as folder:
        check(Path(folder))
