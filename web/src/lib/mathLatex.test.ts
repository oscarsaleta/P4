import { describe, expect, it } from 'vitest';
import { exprToLatex, parseFormattedLogLines, parseStudyLogLines, renderLatex } from './mathLatex';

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
      'V(3) = -1.25e-6',
      "U1: z1' = -z1^2 + z2, z2' = -z1*z2",
      "z1' = z2^2 - 1",
      'Plain summary note.',
    ].join('\n');

    const lines = parseStudyLogLines(log);
    expect(lines).toHaveLength(6);
    expect(lines[0].some((s) => s.kind === 'math' && s.latex.includes('H(x, y)'))).toBe(true);
    expect(lines[1].some((s) => s.kind === 'math' && s.latex.includes('\\operatorname{div}'))).toBe(true);
    expect(lines[2].some((s) => s.kind === 'math' && s.latex.includes('V_{3}') && s.latex.includes('10^{-6}'))).toBe(true);
    expect(
      lines[3].some(
        (s) =>
          s.kind === 'math' &&
          s.latex.includes('U_{1}') &&
          s.latex.includes("z_{1}'") &&
          s.latex.includes("z_{2}'"),
      ),
    ).toBe(true);
    expect(lines[4].some((s) => s.kind === 'math' && s.latex.includes("z_{1}'"))).toBe(true);
    expect(lines[5]).toEqual([{ kind: 'text', value: 'Plain summary note.' }]);
  });

  it('formats scientific notation cleanly', () => {
    expect(exprToLatex('2.5e+4*x - 1.25e-6')).toBe('2.5 \\times 10^{4} x - 1.25 \\times 10^{-6}');
  });

  it('preserves explicit \\cdot before \\frac while omitting redundant \\cdot elsewhere', () => {
    expect(exprToLatex('2 * 1/3')).toBe('2 \\cdot \\frac{1}{3}');
    expect(exprToLatex('1/2 * 1/3')).toBe('\\frac{1}{2} \\cdot \\frac{1}{3}');
    expect(exprToLatex('x * 1/3')).toBe('x \\cdot \\frac{1}{3}');
    expect(exprToLatex('1/2 * x')).toBe('\\frac{1}{2} x');
    expect(exprToLatex('2 * alpha')).toBe('2 \\alpha');
    expect(exprToLatex('2 * sqrt(2)')).toBe('2 \\sqrt{2}');
  });

  it('marks ASCII sector diagrams and dividers as monospace in parseFormattedLogLines', () => {
    const log = [
      '  U1: z1\' = z2, z2\' = -z1',
      '  Sector representation (counterclockwise):',
      '     |       |    ',
      '    ^  HYP  v  HYP',
      '     |       |    ',
      '  -<-*->- ->-*-<- ',
      '    01      02    ',
      '',
      '------------------------------------------------------------',
      'V(3) = -1.25e-6',
    ].join('\n');

    const lines = parseFormattedLogLines(log);
    expect(lines).toHaveLength(10);
    expect(lines[0].mono).toBe(false);
    expect(lines[1].mono).toBe(false);
    expect(lines[2].mono).toBe(true);
    expect(lines[3].mono).toBe(true);
    expect(lines[4].mono).toBe(true);
    expect(lines[5].mono).toBe(true);
    expect(lines[6].mono).toBe(true);
    expect(lines[7].mono).toBe(false);
    expect(lines[8].mono).toBe(true);
    expect(lines[9].mono).toBe(false);
    expect(lines[9].segments.some((s) => s.kind === 'math')).toBe(true);
  });
});
