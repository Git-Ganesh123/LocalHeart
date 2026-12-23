import { ageOf } from '../age';
import { gb, type Hardware, type LocalModel, type Offer } from '../api';

/** Plain facts about a brain on this computer: what it is, and what it costs. */
export function ModelInfo({ o, mine, hw }: { o: Offer; mine?: LocalModel; hw: Hardware | null }) {
  const size = mine?.size ?? o.pick.size;
  const sizeGb = size / 1e9;
  // Same sums as the app's core (catalog.rs), for the file you have or would get.
  const need = mine ? Math.round((sizeGb + (0.05 + o.params * 0.025) * 4 + 0.7) * 10) / 10 : o.needGb;
  const wps = mine && hw ? Math.round(((hw.speedGbs * 0.75) / Math.max(sizeGb, 0.1)) * 0.66) : Math.round(o.wordsPerSec);
  const budget = hw?.budgetGb ?? 0;
  const fit = mine ? (need <= 0.8 * budget && wps >= 8 ? 'great' : need <= budget && wps >= 4 ? 'ok' : 'big') : o.fit;
  const age = ageOf(o);
  const disk = hw?.diskFreeGb ?? 0;

  const roomy = need <= 0.8 * budget;
  const verdict = {
    great: 'Leaves plenty of room. Your other apps stay smooth while you chat.',
    ok: roomy
      ? 'Fits easily, but replies are slower on this computer. Fine for short questions.'
      : 'Fits, but it’s snug. Close heavy apps (games, lots of browser tabs) while you chat.',
    big: 'Would squeeze this computer and could freeze it, so LocalHeart won’t run it. Pick one marked Runs great.',
  }[fit];

  return (
    <div className="model-info">
      <p className="lead">{o.summary || o.tagline}</p>
      <dl>
        <div>
          <dt>Download</dt>
          <dd>{gb(size)} GB{disk ? <span> · {mine ? 'already on this computer' : `you have ${Math.round(disk)} GB free`}</span> : null}</dd>
        </div>
        <div>
          <dt>Memory while chatting</dt>
          <dd>about {need.toFixed(1)} GB{hw ? <span> · of the {budget.toFixed(1)} GB LocalHeart lets AI use on this {Math.round(hw.ramGb)} GB computer</span> : null}</dd>
        </div>
        <div>
          <dt>Speed</dt>
          <dd>about {wps} words a second{wps >= 8 ? <span> · replies start in seconds</span> : <span> · slower, you’ll see it think</span>}</dd>
        </div>
        <div>
          <dt>Knowledge</dt>
          <dd>{age.detail}{o.knows && <span> · as its makers say</span>}</dd>
        </div>
        {o.best && (
          <div>
            <dt>Settings</dt>
            <dd>tuned the way {o.best.by} recommends</dd>
          </div>
        )}
      </dl>
      <p className={`verdict ${fit}`}><i />{verdict}</p>
      <p className="fine">Memory is only used while the chat is open, and freed after 10 quiet minutes. Remove a brain any time to get the space back.</p>
    </div>
  );
}
