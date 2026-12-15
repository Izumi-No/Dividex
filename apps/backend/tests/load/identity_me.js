// Identity module - /me endpoint test (pre-authenticated users)
import http from 'k6/http';
import { check } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const meDuration = new Trend('me_duration');

export const options = {
  stages: [
    { duration: '10s', target: 100 },
    { duration: '30s', target: 300 },
    { duration: '10s', target: 500 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    http_req_duration: ['p(95)<500'],
    http_req_failed: ['rate<0.01'],
    errors: ['rate<0.01'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

// Pre-register and login users in setup
export function setup() {
  const users = [];
  for (let i = 0; i < 100; i++) {
    const email = `me-test-${i}@test.com`;
    const password = 'password123';
    http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    const loginRes = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    if (loginRes.status === 200) {
      const tokens = loginRes.json();
      users.push({ access_token: tokens.access_token });
    }
  }
  return { users };
}

export default function (data) {
  const user = data.users[__VU % data.users.length];

  const start = new Date();
  const res = http.get(`${BASE_URL}/users/me`, {
    headers: { 'Authorization': `Bearer ${user.access_token}` },
  });
  meDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'me 200': (r) => r.status === 200 });
}

export function handleSummary(data) {
  return { 'stdout': textSummary(data) };
}

function textSummary(data) {
  const { metrics } = data;
  let out = '\n=== /ME ONLY TEST ===\n';
  if (metrics.me_duration) {
    const m = metrics.me_duration;
    out += `me: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
  }
  if (metrics.http_req_duration) {
    const m = metrics.http_req_duration;
    out += `http_req_duration: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
  }
  if (metrics.errors) {
    out += `error_rate: ${(metrics.errors.values.rate * 100).toFixed(2)}%\n`;
  }
  return out;
}