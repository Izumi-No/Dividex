// Identity module - Token refresh test (pre-authenticated users, unique per VU)
import http from 'k6/http';
import { check } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const refreshDuration = new Trend('refresh_duration');

export const options = {
  stages: [
    { duration: '10s', target: 50 },
    { duration: '30s', target: 100 },
    { duration: '10s', target: 200 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    http_req_duration: ['p(95)<2000'],
    http_req_failed: ['rate<0.02'],
    errors: ['rate<0.02'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

// Pre-register and login users in setup - more users than VUs
export function setup() {
  const users = [];
  for (let i = 0; i < 500; i++) {
    const email = `refresh-test-${i}@test.com`;
    const password = 'password123';
    http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    const loginRes = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    if (loginRes.status === 200) {
      const tokens = loginRes.json();
      users.push({ session_id: tokens.session_id, refresh_token: tokens.refresh_token });
    }
  }
  return { users };
}

export default function (data) {
  const user = data.users[__VU % data.users.length];

  const start = new Date();
  const res = http.post(`${BASE_URL}/auth/refresh`, JSON.stringify({ 
    session_id: user.session_id, 
    refresh_token: user.refresh_token 
  }), {
    headers: { 'Content-Type': 'application/json' },
  });
  refreshDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'refresh 200': (r) => r.status === 200 });
}

export function handleSummary(data) {
  return { 'stdout': textSummary(data) };
}

function textSummary(data) {
  const { metrics } = data;
  let out = '\n=== REFRESH ONLY TEST ===\n';
  if (metrics.refresh_duration) {
    const m = metrics.refresh_duration;
    out += `refresh: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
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