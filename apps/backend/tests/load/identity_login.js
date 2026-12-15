// Identity module - Login only test (pre-registered users)
import http from 'k6/http';
import { check } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const loginDuration = new Trend('login_duration');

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

// Pre-register users in setup
export function setup() {
  const users = [];
  for (let i = 0; i < 200; i++) {
    const email = `login-test-${i}@test.com`;
    const password = 'password123';
    http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
      headers: { 'Content-Type': 'application/json' },
    });
    users.push({ email, password });
  }
  return { users };
}

export default function (data) {
  const user = data.users[__VU % data.users.length];

  const start = new Date();
  const res = http.post(`${BASE_URL}/auth/login`, JSON.stringify(user), {
    headers: { 'Content-Type': 'application/json' },
  });
  loginDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'login 200': (r) => r.status === 200 });
}

export function handleSummary(data) {
  return { 'stdout': textSummary(data) };
}

function textSummary(data) {
  const { metrics } = data;
  let out = '\n=== LOGIN ONLY TEST ===\n';
  if (metrics.login_duration) {
    const m = metrics.login_duration;
    out += `login: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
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