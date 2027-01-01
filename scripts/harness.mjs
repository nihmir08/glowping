// What the tests need to start the program and to control it. Each system has its own way, and both offer the same.
export const linux = process.platform === 'linux';
export const plasma = linux && process.env.GLOWPING_DESKTOP === 'KDE';
/** Programs may decide themselves where their windows are. */
export const places = !linux || process.env.GLOWPING_X11 === '1';
export const { work, shots, sleep, outside, again, open } = await import(linux ? './harness.linux.mjs' : './harness.windows.mjs');
