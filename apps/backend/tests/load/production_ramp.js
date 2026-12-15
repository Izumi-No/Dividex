// k6 production ramp test - gradual load increase to find saturation point
// Run: k6 run tests/load/production_ramp.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const loginDuration = new Trend('login_duration');
const registerDuration = new Trend('register_duration');
const refreshDuration = new Trend('refresh_duration');
const meDuration = new Trend('me_duration');

export const options = {
  stages: [
    // Warm-up
    { duration: '30s', target: 5 },
    // Ramp up to find saturation
    { duration: '2m', target: 25 },
    { duration: '2m', target: 50 },
    { duration: '2m', target: 100 },
    { duration: '2m', target: 200 },
    { duration: '2m', target: 300 },
    { duration: '2m', target: 400 },
    { duration: '2m', target: 500 },
    // Sustain at max
    { duration: '2m', target: 500 },
    // Ramp down
    { duration: '30s', target: 0 },
  ],
  thresholds: {
    http_req_duration: ['p(95)<5000'], // 5s p95 under normal load
    http_req_failed: ['rate<0.02'],    // <2% error rate
    errors: ['rate<0.02'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

export default function () {
  const email = `ramp-${__VU}-${__ITER}@test.com`;
  const password = 'password123';

  // Register
  let start = new Date();
  let res = http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  registerDuration.add(new Date() - start);
  errorRate.add(res.status !== 200 && res.status !== 409);
  check(res, { 'register ok': (r) => r.status === 200 || r.status === 409 });

  // Login
  start = new Date();
  res = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  loginDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'login ok': (r) => r.status === 200 });

  if (res.status !== 200) return;

  const tokens = res.json();
  const refreshToken = tokens.refresh_token;
  const sessionId = tokens.session_id;

  // Refresh
  start = new Date();
  res = http.post(`${BASE_URL}/auth/refresh`, JSON.stringify({ session_id: sessionId, refresh_token: refreshToken }), {
    headers: { 'Content-Type': 'application/json' },
  });
  refreshDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'refresh ok': (r) => r.status === 200 });

  // Me
  start = new Date();
  res = http.get(`${BASE_URL}/users/me`, {
    headers: { 'Authorization': `Bearer ${tokens.access_token}` },
  });
  meDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'me ok': (r) => r.status === 200 });

  sleep(1); // Think time
}

export function handleSummary(data) {
  const summary = {
    'stdout': textSummary(data, { indent: ' ', enableColors: true }),
    'summary.json': JSON.stringify(data, null, 2),
  };
  return summary;
}