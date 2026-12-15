// k6 token rotation stress test
// Tests concurrent refresh attempts to validate rotation protection
// Run: k6 run tests/load/token_rotation.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check } from 'k6';
import { Rate, Counter } from 'k6/metrics';

const rotationErrors = new Rate('rotation_errors');
const rotationSuccess = new Counter('rotation_success');
const raceConditionDetected = new Counter('race_condition_detected');

export const options = {
  stages: [
    { duration: '10s', target: 20 },
    { duration: '30s', target: 50 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    rotation_errors: ['rate<0.05'],
    race_condition_detected: ['count<10'], // Should be 0 if rotation works correctly
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

const users = [];
for (let i = 0; i < 50; i++) {
  users.push({ email: `rotation-${i}@test.com`, password: 'password123' });
}

export function setup() {
  // Pre-register users
  users.forEach(user => {
    http.post(`${BASE_URL}/auth/register`, JSON.stringify(user), {
      headers: { 'Content-Type': 'application/json' },
    });
  });
  return { users };
}

export default function (data) {
  const user = data.users[__VU % data.users.length];
  
  // Login
  let res = http.post(`${BASE_URL}/auth/login`, JSON.stringify(user), {
    headers: { 'Content-Type': 'application/json' },
  });
  
  if (res.status !== 200) {
    rotationErrors.add(1);
    return;
  }
  
  const tokens = res.json();
  const sessionId = tokens.session_id;
  const refreshToken = tokens.refresh_token;

  // Fire 5 concurrent refresh requests with the SAME refresh token
  // Only ONE should succeed, the rest should fail with "session expired"
  const refreshPayload = JSON.stringify({ 
    session_id: sessionId, 
    refresh_token: refreshToken 
  });

  const responses = http.batch([
    ['POST', `${BASE_URL}/auth/refresh`, refreshPayload, { headers: { 'Content-Type': 'application/json' } }],
    ['POST', `${BASE_URL}/auth/refresh`, refreshPayload, { headers: { 'Content-Type': 'application/json' } }],
    ['POST', `${BASE_URL}/auth/refresh`, refreshPayload, { headers: { 'Content-Type': 'application/json' } }],
    ['POST', `${BASE_URL}/auth/refresh`, refreshPayload, { headers: { 'Content-Type': 'application/json' } }],
    ['POST', `${BASE_URL}/auth/refresh`, refreshPayload, { headers: { 'Content-Type': 'application/json' } }],
  ]);

  let successCount = 0;
  let expiredCount = 0;
  let otherErrors = 0;

  responses.forEach(r => {
    if (r.status === 200) {
      successCount++;
      rotationSuccess.add(1);
    } else if (r.status === 401) {
      const body = r.json();
      if (body.error === 'session expired' || body.error === 'SessionExpired') {
        expiredCount++;
      } else {
        otherErrors++;
        rotationErrors.add(1);
      }
    } else {
      otherErrors++;
      rotationErrors.add(1);
    }
  });

  // Validate: exactly 1 success, 4 expired
  if (successCount !== 1) {
    raceConditionDetected.add(1);
    rotationErrors.add(1);
  }
  
  if (expiredCount !== 4) {
    raceConditionDetected.add(1);
    rotationErrors.add(1);
  }

  check(null, {
    'exactly one refresh succeeded': () => successCount === 1,
    'four refreshes expired': () => expiredCount === 4,
    'no other errors': () => otherErrors === 0,
  });
}