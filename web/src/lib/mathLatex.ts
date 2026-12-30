import katex from 'katex';

const GREEK_NAMES = new Set([
  'alpha',
  'beta',
  'gamma',
  'delta',
  'epsilon',
  'varepsilon',
  'zeta',
  'eta',
  'theta',
  'vartheta',
  'iota',
  'kappa',
  'lambda',
  'mu',
  'nu',
  'xi',
  'pi',
  'rho',
  'sigma',
  'tau',
  'upsilon',
  'phi',
  'varphi',
  'chi',
  'psi',
  'omega',
  'Gamma',
  'Delta',
  'Theta',
  'Lambda',
  'Xi',
  'Pi',
  'Sigma',
  'Phi',
  'Psi',
  'Omega',
]);

function formatIdentifier(id: string): string {
  if (id === 'Pi' || id === 'pi') return '\\pi';
  if (GREEK_NAMES.has(id)) return `\\${id}`;
  const m = id.match(/^([A-Za-z]+?)(\d+)$/);
  if (m) {
    const base = GREEK_NAMES.has(m[1]) ? `\\${m[1]}` : m[1];
    return `${base}_{${m[2]}}`;
  }
  return id;
}

/**
 * Convert a P4 polynomial/expression string into clean LaTeX suitable for KaTeX.
 * Never throws on partial or malformed user input while typing.
 */
export function exprToLatex(expr: string): string {
  let s = expr.trim();
  if (!s) return '0';

  // Normalize unicode minus and whitespace around operators
  s = s.replace(/−/g, '-');

  // Function calls: sqrt(arg) -> \sqrt{arg}, exp(arg) -> e^{arg}
  s = convertFunction(s, 'sqrt', (arg) => `\\sqrt{${exprToLatex(arg)}}`);
  s = convertFunction(s, 'exp', (arg) => `e^{${exprToLatex(arg)}}`);
  s = convertFunction(s, 'sin', (arg) => `\\sin(${exprToLatex(arg)})`);
  s = convertFunction(s, 'cos', (arg) => `\\cos(${exprToLatex(arg)})`);

  // Convert scientific notation like -1.25e-6 or 2.5e+4 to LaTeX \times 10^{...}
  s = s.replace(
    /(\d+(?:\.\d+)?)[eE]([+-]?\d+)/g,
    (_, mant, exp) => `${mant} \\times 10^{${exp.replace(/^\+/, '')}}`,
  );

  // Convert simple numeric fractions like 3/4 (not followed by identifier/paren)
  s = s.replace(/(?<![A-Za-z0-9_)])(\d+)\s*\/\s*(\d+)(?![A-Za-z0-9_(])/g, '\\frac{$1}{$2}');

  // Powers with parenthesized exponents or multi-digit/symbolic exponents
  s = convertPowers(s);

  // Convert identifiers (Greek names, Pi, subscripted names like a1 -> a_1)
  // Skip already-emitted LaTeX commands starting with backslash
  s = s.replace(/(\\[A-Za-z]+)|([A-Za-z][A-Za-z0-9]*)/g, (match, cmd, ident) => {
    if (cmd) return cmd;
    return formatIdentifier(ident);
  });

  // Multiplication: implicit between number/ident/paren and ident/paren/backslash,
  // explicit \cdot between adjacent digits or before \frac
  s = s.replace(/\s*\*\s*/g, ' \\cdot ');
  // Clean up redundant \cdot when multiplying coefficient by variable/group (keep before \frac)
  s = s.replace(/(\d)\s*\\cdot\s*(?=(?!\\frac\b)[A-Za-z\\(])/g, '$1 ');
  s = s.replace(/([A-Za-z}\)])\s*\\cdot\s*(?=(?!\\frac\b)[A-Za-z\\(])/g, '$1 ');

  // Normalize minus/plus spacing without adding spaces inside leading unary signs
  s = s.replace(/\s*([+-])\s*/g, ' $1 ').trim();
  s = s.replace(/\{\s*([+-])\s+/g, '{$1');
  s = s.replace(/\(\s*([+-])\s+/g, '($1');
  s = s.replace(/^-\s+/, '-');
  return s;
}

function convertFunction(
  input: string,
  name: string,
  wrap: (arg: string) => string,
): string {
  const token = `${name}(`;
  let out = '';
  let i = 0;
  while (i < input.length) {
    const idx = input.indexOf(token, i);
    if (idx === -1) {
      out += input.slice(i);
      break;
    }
    const prev = idx > 0 ? input[idx - 1] : '';
    if (/[A-Za-z0-9_\\]/.test(prev)) {
      out += input.slice(i, idx + token.length);
      i = idx + token.length;
      continue;
    }
    // Find matching closing paren
    let depth = 1;
    let j = idx + token.length;
    while (j < input.length && depth > 0) {
      if (input[j] === '(') depth += 1;
      else if (input[j] === ')') depth -= 1;
      j += 1;
    }
    if (depth !== 0) {
      out += input.slice(i);
      break;
    }
    out += input.slice(i, idx);
    out += wrap(input.slice(idx + token.length, j - 1));
    i = j;
  }
  return out;
}

function convertPowers(input: string): string {
  let out = '';
  let i = 0;
  while (i < input.length) {
    if (input[i] !== '^') {
      out += input[i];
      i += 1;
      continue;
    }
    let j = i + 1;
    while (j < input.length && input[j] === ' ') j += 1;
    if (input[j] === '(') {
      let depth = 1;
      let k = j + 1;
      while (k < input.length && depth > 0) {
        if (input[k] === '(') depth += 1;
        else if (input[k] === ')') depth -= 1;
        k += 1;
      }
      if (depth === 0) {
        out += `^{${input.slice(j + 1, k - 1)}}`;
        i = k;
        continue;
      }
    }
    const m = input.slice(j).match(/^([+-]?[A-Za-z0-9.]+)/);
    if (m) {
      out += `^{${m[1]}}`;
      i = j + m[1].length;
    } else {
      out += '^';
      i += 1;
    }
  }
  return out;
}

/**
 * Render LaTeX to HTML + MathML string using KaTeX.
 */
export function renderLatex(latex: string, displayMode = false): string {
  return katex.renderToString(latex, {
    displayMode,
    throwOnError: false,
    strict: 'ignore',
    output: 'htmlAndMathml',
  });
}

export type LogSegment =
  | { kind: 'text'; value: string }
  | { kind: 'math'; latex: string };

export interface FormattedLogLine {
  segments: LogSegment[];
  mono: boolean;
}

/**
 * Parse a study log (`fin_log`, `inf_log`, or extended variants) into lines
 * composed of plain text and LaTeX math segments. Preserves monospace alignment
 * for ASCII sector diagrams and horizontal divider rules.
 */
export function parseStudyLogLines(log: string): LogSegment[][] {
  if (!log) return [];
  return log.split(/\r?\n/).map(parseStudyLogLine);
}

/**
 * Parse a study log into formatted lines with a `mono` flag for ASCII sector
 * representations and divider rules so KaTeX does not disturb spacing.
 */
export function parseFormattedLogLines(log: string): FormattedLogLine[] {
  if (!log) return [];
  const rawLines = log.split(/\r?\n/);
  const out: FormattedLogLine[] = [];
  let inDiagram = false;

  for (const line of rawLines) {
    const trimmed = line.trim();
    if (inDiagram) {
      if (!trimmed) {
        inDiagram = false;
        out.push({ segments: [{ kind: 'text', value: '' }], mono: false });
        continue;
      }
      if (/^[-#]{8,}$/.test(trimmed)) {
        inDiagram = false;
        out.push({ segments: [{ kind: 'text', value: line }], mono: true });
        continue;
      }
      out.push({ segments: [{ kind: 'text', value: line }], mono: true });
      continue;
    }
    if (/^Sector representation\s*\(counterclockwise\):$/i.test(trimmed)) {
      inDiagram = true;
      out.push({ segments: [{ kind: 'text', value: line }], mono: false });
      continue;
    }
    if (/^[-#]{8,}$/.test(trimmed)) {
      out.push({ segments: [{ kind: 'text', value: line }], mono: true });
      continue;
    }
    out.push({ segments: parseStudyLogLine(line), mono: false });
  }
  return out;
}

function parseStudyLogLine(line: string): LogSegment[] {
  const trimmed = line.trim();
  if (!trimmed) return [{ kind: 'text', value: '' }];

  // Hamiltonian line: "The reduced system is Hamiltonian: H(x, y) = ..."
  const hamMatch = line.match(/^(.*?)H\(x,\s*y\)\s*=\s*(.+)$/);
  if (hamMatch) {
    return [
      { kind: 'text', value: hamMatch[1] },
      { kind: 'math', latex: `H(x, y) = ${exprToLatex(hamMatch[2])}` },
    ];
  }

  // Lyapunov constant lines: "V(3) = ..." or "V_3 = ..."
  const vMatch = line.match(/^(\s*)(V\([^)]+\)|V_\d+)\s*=\s*([^,;]+)(.*)$/);
  if (vMatch) {
    const lhs = vMatch[2].replace(/^V\((\d+)\)$/, 'V_{$1}');
    return [
      { kind: 'text', value: vMatch[1] },
      { kind: 'math', latex: `${lhs} = ${exprToLatex(vMatch[3])}` },
      ...(vMatch[4] ? [{ kind: 'text' as const, value: vMatch[4] }] : []),
    ];
  }

  // Transformed infinity chart lines: "U1: z1' = ..., z2' = ..."
  const chartMatch = line.match(
    /^(\s*)([UV][12]):\s*z1'\s*=\s*(.+?),\s*z2'\s*=\s*(.+)$/,
  );
  if (chartMatch) {
    const lhs = formatIdentifier(chartMatch[2]);
    return [
      { kind: 'text', value: chartMatch[1] },
      {
        kind: 'math',
        latex: `${lhs}:\\; z_{1}' = ${exprToLatex(chartMatch[3])},\\; z_{2}' = ${exprToLatex(chartMatch[4])}`,
      },
    ];
  }

  // Chart / vector field equations: "x' = ...", "y' = ...", "dx/dt = ...", "u' = ...", "v' = ..."
  const eqMatch = line.match(/^(\s*)([xyuvz]\d?'|d[xy]\/dt|P|Q|U\d|V\d)\s*=\s*(.+)$/);
  if (eqMatch) {
    const lhsRaw = eqMatch[2];
    const lhs =
      lhsRaw === 'dx/dt'
        ? '\\dot{x}'
        : lhsRaw === 'dy/dt'
          ? '\\dot{y}'
          : lhsRaw.endsWith("'")
            ? `${formatIdentifier(lhsRaw.slice(0, -1))}'`
            : formatIdentifier(lhsRaw);
    return [
      { kind: 'text', value: eqMatch[1] },
      { kind: 'math', latex: `${lhs} = ${exprToLatex(eqMatch[3])}` },
    ];
  }

  // Inline div(...) = ... inside Bendixson-Dulac log line
  const divMatch = line.match(/^(.*?)div\(([^)]*)\)\s*=\s*([^;.]+)(.*)$/);
  if (divMatch) {
    return [
      { kind: 'text', value: divMatch[1] },
      {
        kind: 'math',
        latex: `\\operatorname{div}(${divMatch[2]}) = ${exprToLatex(divMatch[3])}`,
      },
      ...(divMatch[4] ? [{ kind: 'text' as const, value: divMatch[4] }] : []),
    ];
  }

  return [{ kind: 'text', value: line }];
}
