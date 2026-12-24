export const CATS = {
  work: ['Work', '#4CAF50', '💼'], comm: ['Communication', '#2196F3', '💬'], meet: ['Meetings', '#9C27B0', '🎥'],
  web: ['Browser', '#FF9800', '🌐'], brk: ['Break', '#795548', '☕'], un: ['Uncategorized', '#9E9E9E', '❓'],
};
export const APPS = [
  ['Code.exe', 'work', '2h 4m 0s', '33.6%', 100], ['chrome.exe', 'web', '1h 22m 31s', '22.4%', 67], ['Slack.exe', 'comm', '0h 51m 9s', '13.9%', 41],
  ['Zoom.exe', 'meet', '0h 45m 0s', '12.2%', 36], ['TimeTracker.exe', 'un', '0h 13m 43s', '3.7%', 11],
];
export const ROWS = [
  { id: 1, app: 'Code.exe', title: 'tracker.rs — time-tracker-app', time: '14:02:11 - 15:10:40', dur: '1h 8m 29s', cat: 'work', active: true },
  { id: 2, app: 'chrome.exe', title: 'Pull requests · GitHub', time: '13:40:02 - 14:02:11', dur: '0h 22m 9s', cat: 'web' },
  { id: 3, app: 'Idle', title: '', time: '13:05:00 - 13:40:02', dur: '0h 35m 2s', cat: 'un', idle: true },
  { id: 4, app: 'Standup', title: '', time: '10:00:00 - 10:15:00', dur: '0h 15m 0s', cat: 'meet', manual: true },
];
