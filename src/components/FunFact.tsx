import { useEffect, useState } from 'react';

/** Little things to learn while you wait. */
const FACTS = [
  'An AI model is a giant file of numbers. Yours is learning-free: it already knows what it knows.',
  'Everything you type stays on this computer. No account, no cloud.',
  'AIs read in “tokens”, small chunks of words. About 3 tokens make 2 words.',
  'Bigger brains know more, but need more memory. LocalHeart picks the size that fits.',
  'Imagination changes how adventurous each next word is. Low is careful, high is playful.',
  'Once downloaded, your AI works with no internet at all. Try it on a plane.',
  'AIs can sound sure and still be wrong. Double-check anything important.',
  'Memory is how much of the chat your AI can see at once. More memory, slower replies.',
  'Hugging Face hosts over a million AI models, shared freely by people around the world.',
  'The engine inside LocalHeart is llama.cpp, an open-source project anyone can use.',
  'An AI doesn’t look things up. It predicts the next word, again and again, very fast.',
  'Shrinking a model so it fits on a laptop is called “quantising”. It’s like a smaller photo file.',
  'LocalHeart is free and open source. Anyone can read every line of its code.',
  'Your graphics chip is great at AI: it does thousands of small sums at the same time.',
];

export function FunFact({ every = 6500 }: { every?: number }) {
  const [i, setI] = useState(() => Math.floor(Math.random() * FACTS.length));
  const [shown, setShown] = useState(true);
  useEffect(() => {
    const t = setInterval(() => {
      setShown(false);
      setTimeout(() => {
        setI((n) => (n + 1) % FACTS.length);
        setShown(true);
      }, 450);
    }, every);
    return () => clearInterval(t);
  }, [every]);
  return (
    <div className="fact-line" aria-live="polite">
      <span className="label">Did you know</span>
      <p style={{ opacity: shown ? 1 : 0, transform: shown ? 'none' : 'translateY(6px)' }}>{FACTS[i]}</p>
    </div>
  );
}
