/** Subsequence fuzzy score; higher is better, -1 when no match. */
export function fuzzyScore(query: string, text: string): number {
  const q = query.toLowerCase().trim();
  const t = text.toLowerCase();
  if (!q) return 0;
  let qi = 0;
  let score = 0;
  let streak = 0;
  let prev = -2;
  for (let i = 0; i < t.length && qi < q.length; i += 1) {
    if (t[i] === q[qi]) {
      streak = prev === i - 1 ? streak + 1 : 0;
      score += 2 + streak * 3;
      if (i === 0 || /[\s:/\-_.]/.test(t[i - 1])) score += 6;
      prev = i;
      qi += 1;
    }
  }
  if (qi < q.length) return -1;
  if (t.includes(q)) score += 12;
  return score - t.length * 0.02;
}
