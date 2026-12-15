// k6 baseline load test
// Run: k6 run tests/load/baseline.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const loginDuration = new Trend('login_duration');
const refreshDuration = new Trend('refresh_duration');
const registerDuration = new Trend('register_duration');
const meDuration = new Trend('me_duration');

export const options = {
  stages: [
    { duration: '30s', target: 50 },   // Ramp up
    { duration: '1m', target: 100 },   // Stay at 100 VUs
    { duration: '30s', target: 0 },    // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(95)<500'],
    http_req_failed: ['rate<0.01'],
    errors: ['rate<0.01'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

export default function () {
  const vuId = __VU;
  const iterId = __ITER;
  const email = `user-${vuId}-${iterId}@test.com`;
  const password = 'password123';

  // Register
  let start = new Date();
  let res = http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  registerDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'register status 200': (r) => r.status === 200 });

  // Login
  start = new Date();
  res = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  loginDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'login status 200': (r) => r.status === 200 });

  if (res.status !== 200) return;

  const tokens = res.json();
  const accessToken = tokens.access_token;
  const refreshToken = tokens.refresh_token;
  const sessionId = tokens.session_id;

  // Refresh
  start = new Date();
  res = http.post(`${BASE_URL}/auth/refresh`, JSON.stringify({ session_id: sessionId, refresh_token: refreshToken }), {
    headers: { 'Content-Type': 'application/json' },
  });
  refreshDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'refresh status 200': (r) => r.status === 200 });

  if (res.status !== 200) return;

  const newTokens = res.json();
  const newAccessToken = newTokens.access_token;

  // Get /me
  start = new Date();
  res = http.get(`${BASE_URL}/users/me`, {
    headers: { Authorization: `Bearer ${newAccessToken}` },
  });
  meDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'me status 200': (r) => r.status === 200 });

  sleep(1);
}

export function handleSummary(data) {
  return {
    'stdout': textSummary(data, { indent: ' ', enableColors: true }),
    'summary.json': JSON.stringify(data),
  };
}

function textSummary(data, options) {
  const { metrics } = data;
  let output = '\n';
  output += '═══════════════════════════════════════\n';
  output += '  BASELINE LOAD TEST SUMMARY\n';
  output += '═══════════════════════════════════════\n\n';
  
  const httpReqDuration = metrics.http_req_duration;
  if (httpReqDuration) {
    output += `  http_req_duration:\n`;
    output += `    avg: ${httpReqDuration.values.avg.toFixed(2)}ms\n`;
    output += `    p(90): ${httpReqDuration.values['p(90)'].toFixed(2)}ms\n`;
    output += `    p(95): ${httpReqDuration.values['p(95)'].toFixed(2)}ms\n`;
    output += `    p(99): ${httpReqDuration.values['p(99)'].toFixed(2)}ms\n`;
    output += `    max: ${httpReqDuration.values.max.toFixed(2)}ms\n\n`;
  }

  const httpReqFailed = metrics.http_req_failed;
  if (httpReqFailed) {
    output += `  http_req_failed: ${(httpReqFailed.values.passes * 100).toFixed(2)}%\n\n`;
  }

  output += '  Custom Metrics:\n';
  ['login_duration', 'refresh_duration', 'register_duration', 'me_duration'].forEach(name => {
    const m = metrics[name];
    if (m) {
      output += `  ${name}:\n`;
      output += `    avg: ${m.values.avg.toFixed(2)}ms\n`;
      output += `    p(95): ${m.values['p(95)'].toFixed(2)}ms\n\n`;
    }
  });

  return output;
}