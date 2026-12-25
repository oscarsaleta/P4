import { describe, expect, it } from 'vitest';
import { exprToLatex, parseStudyLogLines, renderLatex } from './mathLatex';

describe('exprToLatex', () => {
  it('converts powers, Greek parameters, fractions, and functions', () => {
    expect(exprToLatex('x^2 + y^12')).toBe('x^{2} + y^{12}');
    expect(exprToLatex('mu*(1 - x^2)*y - x')).toBe('\\mu (1 - x^{2}) y - x');
    expect(exprToLatex('sqrt(x^2 + 1) + exp(-t) + Pi/2')).toBe(
      '\\sqrt{x^{2} + 1} + e^{-t} + \\pi/2',
    );
    expect(exprToLatex('3/4*x^3 + a1*y')).toBe('\\frac{3}{4} x^{3} + a_{1} y');
  });

  it('handles empty and malformed strings gracefully', () => {
    expect(exprToLatex('')).toBe('0');
    expect(exprToLatex('sqrt(x +')).toContain('sqrt');
  });
});

describe('renderLatex', () => {
  it('returns KaTeX HTML + MathML markup', () => {
    const html = renderLatex('\\dot{x} = y');
    expect(html).toContain('katex');
    expect(html).toContain('<math');
  });
});

describe('parseStudyLogLines', () => {
  it('extracts math segments for Hamiltonians, Lyapunov constants, charts, and divergence', () => {
    const log = [
      'The reduced system is Hamiltonian: H(x, y) = 1/2*x^2 + 1/2*y^2',
      'Bendixson–Dulac: div(P, Q) = 2*x - y (sign varies).',
      'V(3) = -1/4',
      "U1 = y^2 - x",
      'Plain summary note.',
    ].join('\n');

    const lines = parseStudyLogLines(log);
    expect(lines).toHaveLength(5);
    expect(lines[0].some((s) => s.kind === 'math' && s.latex.includes('H(x, y)'))).toBe(true);
    expect(lines[1].some((s) => s.kind === 'math' && s.latex.includes('\\operatorname{div}'))).toBe(true);
    expect(lines[2].some((s) => s.kind === 'math' && s.latex.includes('V_{3}'))).toBe(true);
    expect(lines[3].some((s) => s.kind === 'math' && s.latex.includes('U_{1}'))).toBe(true);
    expect(lines[4]).toEqual([{ kind: 'text', value: 'Plain summary note.' }]);
  });
});
