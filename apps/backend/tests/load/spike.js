// k6 spike test - sudden burst of traffic
// Run: k6 run tests/load/spike.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate } from 'k6/metrics';

const errorRate = new Rate('errors');

export const options = {
  stages: [
    { duration: '10s', target: 10 },    // Normal load
    { duration: '10s', target: 500 },   // SPIKE to 500 VUs
    { duration: '20s', target: 500 },   // Sustain spike
    { duration: '10s', target: 10 },    // Back to normal
    { duration: '10s', target: 0 },     // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(99)<2000'],  // Allow higher latency during spike
    http_req_failed: ['rate<0.05'],     // Allow 5% error rate during spike
    errors: ['rate<0.05'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

export default function () {
  const email = `spike-${__VU}-${__ITER}@test.com`;
  const password = 'password123';

  // Quick register/login/refresh cycle
  let res = http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  errorRate.add(res.status !== 200 && res.status !== 409); // 409 = already exists (race)
  check(res, { 'register ok': (r) => r.status === 200 || r.status === 200 || r.status === 409 });

  res = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  errorRate.add(res.status !== 200);
  check(res, { 'login ok': (r) => r.status === 200 });

  if (res.status !== 200) return;

  const tokens = res.json();
  const refreshToken = tokens.refresh_token;
  const sessionId = tokens.session_id;

  res = http.post(`${BASE_URL}/auth/refresh`, JSON.stringify({ session_id: sessionId, refresh_token: refreshToken }), {
    headers: { 'Content-Type': 'application/json' },
  });
  errorRate.add(res.status !== 200);
  check(res, { 'refresh ok': (r) => r.status === 200 });

  sleep(0.1); // Minimal sleep during spike
}