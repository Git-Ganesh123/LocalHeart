import { needs, pick, useVoice } from '../voice';
import { Heart } from './Heart';
import { IconDown } from './Icons';
import { Sheet } from './Share';

/** What the microphone hears, in place of the text box. */
export function Wave() {
  const { mic, wave } = useVoice();
  return (
    <div className={`lh-wave ${mic}`}>
      <span className="sr" role="status">{mic === 'on' ? 'Listening' : mic === 'writing' ? 'Writing it down' : 'Opening the microphone'}</span>
      {mic === 'writing' ? (
        <span className="lh-writing">Writing it down<span className="dots"><i /><i /><i /></span></span>
      ) : (
        wave.map((l, i) => <i key={i} style={{ transform: `scaleY(${0.08 + l * 0.92})` }} />)
      )}
    </div>
  );
}

/** The one-time download, asked for the first time someone talks or listens. */
export function VoiceSheet() {
  const { sheet, status, aloud, getting, problem, get, next, voice } = useVoice();
  if (!sheet || !status) return null;
  const { mb } = needs(status, sheet, aloud, next ?? voice);
  const talk = sheet === 'talk';
  const title = talk ? 'Talk to your AI' : sheet === 'languages' ? 'More languages' : next ? `Get ${pick(status, next).name}` : 'Hear your AI';
  const about = sheet === 'languages' ? 'This answer isn’t in English. Add 30 more languages.'
    : talk && aloud !== 'never' ? 'Speak, and it speaks back.' : talk ? 'Speak instead of typing.' : 'Any answer, read aloud.';
  return (
    <Sheet title={title} onClose={() => useVoice.setState({ sheet: null })}>
      <div className="lh-voice-hero"><Heart size={88} ripple mode={getting !== null ? 'think' : 'idle'} /></div>
      <p className="muted" style={{ fontSize: 14, textAlign: 'center' }}>
        {about} {talk ? 'Your voice never leaves this computer.' : 'It all runs on this computer.'}
      </p>
      {problem && <p className="error" role="alert">{problem}</p>}
      {getting === null ? (
        <button className="btn" style={{ height: 48 }} onClick={get}><IconDown />{problem ? 'Try again' : 'Get voice'} · {mb} MB</button>
      ) : (
        <div className="lh-voice-bar" role="progressbar" aria-label="Getting voice" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(getting * 100)}>
          <i style={{ transform: `scaleX(${getting})` }} /><span className="mono">{Math.round(getting * 100)}%</span>
        </div>
      )}
    </Sheet>
  );
}
