// Token rotation race condition test for Dividex auth API
// Tests concurrent refresh token usage
// Run with: k6 run tests/load/token_rotation.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

export const options = {
  stages: [
    { duration: '30s', target: 20 },  // Ramp up
    { duration: '2m', target: 50 },   // Concurrent refresh attempts
    { duration: '30s', target: 0 },   // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(95)<1000'],
    http_req_failed: ['rate<0.05'],
    checks: ['rate>0.95'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';
const AUTH_BASE = `${BASE_URL}/api/v1/auth`;

const errorRate = new Rate('errors');
const refreshDuration = new Trend('refresh_duration');
const concurrentRefreshSuccess = new Counter('concurrent_refresh_success');
const concurrentRefreshFailure = new Counter('concurrent_refresh_failure');

// Shared refresh token - in real test, this would be obtained from login
let refreshToken = __ENV.REFRESH_TOKEN || 'test-refresh-token';

export function setup() {
  // Login to get initial refresh token
  const loginRes = http.post(`${BASE_URL}/api/v1/auth/login`, JSON.stringify({
    email: __ENV.TEST_EMAIL || 'test@example.com',
    password: __ENV.TEST_PASSWORD || 'password123',
  }), {
    headers: { 'Content-Type': 'application/json' },
  });
  
  if (loginRes.status === 200) {
    const data = loginRes.json();
    return { refreshToken: data.data?.refresh_token || 'test-token' };
  }
  return { refreshToken: 'test-token' };
}

export default function (data) {
  const refreshToken = data.refreshToken;
  
  // Concurrent refresh attempts from multiple VUs
  // This simulates multiple devices trying to use the same refresh token
  
  const refreshPayload = JSON.stringify({
    refresh_token: refreshToken,
  });

  const headers = {
    'Content-Type': 'application/json',
  };

  const start = new Date();
  const res = http.post(`${AUTH_BASE}/refresh`, refreshPayload, { headers });
  refreshDuration.add(new Date() - start);

  const success = check(res, {
    'refresh status 200': (r) => r.status === 200,
    'has access token': (r) => r.json().data?.access_token !== undefined,
    'has new refresh token': (r) => r.json().data?.refresh_token !== undefined,
  });

  if (success) {
    concurrentRefreshSuccess.add(1);
    // Update shared token for next iteration (in real scenario, token would be rotated)
    // Note: In real test, we'd need shared state between VUs
  } else {
    concurrentRefreshFailure.add(1);
    errorRate.add(true);
  }

  sleep(1);
}

export function teardown(data) {
  // Cleanup
}