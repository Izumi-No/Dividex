// k6 soak test - sustained load over time
// Run: k6 run tests/load/soak.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const memoryUsage = new Trend('memory_usage');

export const options = {
  stages: [
    { duration: '5m', target: 50 },   // Ramp up
    { duration: '1h', target: 50 },   // Sustained load for 1 hour
    { duration: '5m', target: 0 },    // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(95)<500'],
    http_req_failed: ['rate<0.01'],
    errors: ['rate<0.01'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

// Pre-create users to avoid registration overhead during soak
const USERS = [];
for (let i = 0; i < 100; i++) {
  USERS.push({ email: `soak-${i}@test.com`, password: 'password123' });
}

export function setup() {
  // Pre-register users
  USERS.forEach(user => {
    http.post(`${BASE_URL}/auth/register`, JSON.stringify(user), {
      headers: { 'Content-Type': 'application/json' },
    });
  });
  return { users: USERS };
}

export default function (data) {
  const user = data.users[__ITER % data.users.length];
  
  // Login
  let res = http.post(`${BASE_URL}/auth/login`, JSON.stringify(user), {
    headers: { 'Content-Type': 'application/json' },
  });
  errorRate.add(res.status !== 200);
  check(res, { 'login ok': (r) => r.status === 200 });

  if (res.status !== 200) {
    sleep(5);
    return;
  }

  const tokens = res.json();
  const accessToken = tokens.access_token;
  const refreshToken = tokens.refresh_token;
  const sessionId = tokens.session_id;

  // Refresh
  res = http.post(`${BASE_URL}/auth/refresh`, JSON.stringify({ session_id: sessionId, refresh_token: refreshToken }), {
    headers: { 'Content-Type': 'application/json' },
  });
  errorRate.add(res.status !== 200);
  check(res, { 'refresh ok': (r) => r.status === 200 });

  // Get /me
  res = http.get(`${BASE_URL}/users/me`, {
    headers: { Authorization: `Bearer ${accessToken}` },
  });
  errorRate.add(res.status !== 200);
  check(res, { 'me ok': (r) => r.status === 200 });

  // Change password occasionally
  if (__ITER % 100 === 0) {
    res = http.post(`${BASE_URL}/users/password`, JSON.stringify({
      current_password: user.password,
      new_password: 'newpassword' + __ITER
    }), {
      headers: { 
        'Content-Type': 'application/json',
        Authorization: `Bearer ${accessToken}`
      },
    });
    errorRate.add(res.status !== 204);
    check(res, { 'password change ok': (r) => r.status === 204 });
  }

  sleep(5); // Realistic think time
}

export function teardown(data) {
  // Cleanup: logout all sessions
  data.users.forEach(user => {
    http.post(`${BASE_URL}/auth/login`, JSON.stringify(user), {
      headers: { 'Content-Type': 'application/json' },
    });
  });
}