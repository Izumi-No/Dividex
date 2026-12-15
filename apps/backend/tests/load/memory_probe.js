// Memory attribution probe: runs each endpoint class separately and reports RSS.
// Usage: k6 run tests/load/memory_probe.js -e BASE_URL=... -e PHASE=me|register|login|refresh
import http from 'k6/http';
import { check, sleep } from 'k6';

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';
const PHASE = __ENV.PHASE || 'me';
const ITERATIONS = parseInt(__ENV.ITERATIONS || '2000', 10);

export const options = {
  scenarios: {
    probe: {
      executor: 'constant-vus',
      vus: parseInt(__ENV.VUS || '20', 10),
      duration: __ENV.DURATION || '45s',
    },
  },
  thresholds: {},
};

export function setup() {
  // Pre-create a pool of users for login/refresh phases.
  const users = [];
  for (let i = 0; i < 100; i++) {
    const email = `probe-${i}-${Date.now()}@test.com`;
    const password = 'password123';
    http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    const loginRes = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    if (loginRes.status === 200) {
      const t = loginRes.json();
      users.push({ email, password, access_token: t.access_token, session_id: t.session_id, refresh_token: t.refresh_token });
    }
  }
  return { users };
}

export default function (data) {
  if (PHASE === 'me') {
    const u = data.users[__VU % data.users.length];
    const res = http.get(`${BASE_URL}/users/me`, {
      headers: { Authorization: `Bearer ${u.access_token}` },
    });
    check(res, { 'me 200': (r) => r.status === 200 });
  } else if (PHASE === 'register') {
    const email = `probe-reg-${__VU}-${__ITER}-${Date.now()}@test.com`;
    const res = http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password: 'password123' }), {
      headers: { 'Content-Type': 'application/json' },
    });
    check(res, { 'register 200': (r) => r.status === 200 });
  } else if (PHASE === 'login') {
    const u = data.users[__VU % data.users.length];
    const res = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email: u.email, password: u.password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    check(res, { 'login 200': (r) => r.status === 200 });
  } else if (PHASE === 'refresh') {
    const u = data.users[__VU % data.users.length];
    const res = http.post(`${BASE_URL}/auth/refresh`, JSON.stringify({ session_id: u.session_id, refresh_token: u.refresh_token }), {
      headers: { 'Content-Type': 'application/json' },
    });
    check(res, { 'refresh ok': (r) => r.status === 200 || r.status === 401 });
  }
  sleep(0.05);
}

export function handleSummary(data) {
  const m = data.metrics;
  return {
    'stdout': `\n=== PHASE=${PHASE} ===\nhttp_reqs=${m.http_reqs.values.count} rate=${m.http_reqs.values.rate.toFixed(1)}/s http_req_duration p95=${m.http_req_duration.values['p(95)'].toFixed(0)}ms errors=${(m.errors.values.rate * 100).toFixed(2)}%\n`,
  };
}
