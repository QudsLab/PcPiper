// How it all looks: the theme, the two colours of the graphs, and how charts are drawn. Both windows use it.
import {css, newTheme, style} from './kit.js';

/** page, panel, bar, raise, line inside, border, ink, text, soft text, faint text, land, empty part of a chart */
const D = (id, name, c) => ({id, name, dark: true, c}), L = (id, name, c) => ({id, name, dark: false, c});
export const THEMES = [
  D('ash', 'Ash', ['#191919', '#212121', '#1d1d1d', '#2a2a2a', '#2d2d2d', '#454545', '#f2f2f2', '#d0d0d0', '#a0a0a0', '#868686', '#404040', '#2e2e2e']),
  D('coal', 'Coal', ['#0d0d0d', '#151515', '#111111', '#1f1f1f', '#222222', '#3a3a3a', '#f2f2f2', '#cccccc', '#999999', '#7f7f7f', '#343434', '#222222']),
  L('paper', 'Paper', ['#f3f4f5', '#ffffff', '#f3f4f5', '#eeeff0', '#e8e9ea', '#cfd1d4', '#131415', '#333537', '#5e6165', '#797c80', '#d5d7da', '#e9eaec']),
  L('sand', 'Sand', ['#f4f1ec', '#fffefc', '#f3f0ea', '#eeeae2', '#eae6dd', '#d3ccc0', '#191612', '#39342d', '#686055', '#837a6d', '#dbd4c8', '#ebe7de']),
];
const NAMES = ['page', 'panel', 'bar', 'raise', 'hair', 'hair2', 'ink', 'body', 'soft', 'faint', 'land', 'grid'];
/** First colour: received, read, and everything with one value. Second: sent and written. For dark, then for light. */
export const PAIRS = [
  ['sky', 'Sky and amber', ['#3f93f0', '#d9801f'], ['#0a78d1', '#c25a06']], ['iris', 'Iris and teal', ['#7b6cf6', '#16a89a'], ['#5b4be0', '#0a8f80']], ['rose', 'Blue and rose', ['#2a9fd0', '#e0568a'], ['#0a7fae', '#c2346c']],
  ['violet', 'Violet and orange', ['#9068f0', '#d9801f'], ['#6d42d8', '#b85a08']], ['aqua', 'Aqua and copper', ['#1baeae', '#e5803c'], ['#008f89', '#c45a16']], ['lime', 'Lime and blue', ['#7a9f1c', '#6d8cff'], ['#5a8200', '#3f5fd8']], ['jade', 'Jade and violet', ['#1fa37a', '#9a6cf0'], ['#0b8560', '#7a44d8']],
];
export const FRESH = {dark: 'ash', light: 'paper', isDark: true, pair: 'sky', small: 'bars', graph: 'line'};
export const themeOf = l => THEMES.find(t => t.id === (l.isDark ? l.dark : l.light)) || THEMES.find(t => t.dark === l.isDark);
export const colours = (l, dark = l.isDark) => (PAIRS.find(p => p[0] === l.pair) || PAIRS[0])[dark ? 2 : 3];
/** Puts the look on this page. */
export function dress(l){
  const r = document.documentElement, t = themeOf(l), [a, b] = colours(l); r.dataset.theme = t.dark ? 'dark' : 'light';
  NAMES.forEach((n, i) => r.style.setProperty('--' + n, t.c[i]));
  for(const [n, v] of [['solid', t.c[1]], ['glass', t.c[1] + (t.dark ? 'b0' : 'b8')], ['tagbg', t.c[1] + 'd8'], ['rx', a], ['tx', b], ['rxt', a], ['txt', b]]) r.style.setProperty('--' + n, v);
  style.small = l.small; style.graph = l.graph; newTheme();
}
