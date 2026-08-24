// Fixtures — docs/contracts.md §12.1-12.4. Used by backend tests and
// frontend storybook/contract tests. Values are illustrative, not real
// credentials.

import type {
  AuthRegisterCustomerRequestDTO,
  AuthRegisterDriverRequestDTO,
  AuthTokenPairDTO,
} from '../contracts';

export * from './trips';

export const customerRegisterRequestFixture: AuthRegisterCustomerRequestDTO = {
  full_name: 'Sara Ali',
  email: 'sara@example.com',
  phone: '+218912345678',
  gender: 'female',
  password: 'StrongPassword#1',
  password_confirm: 'StrongPassword#1',
};

export const customerRegisterResponseFixture: AuthTokenPairDTO = {
  access_token: 'jwt-access',
  refresh_token: 'jwt-refresh',
  token_type: 'Bearer',
  expires_in: 3600,
  session: {
    user_id: 'usr_01',
    role: 'customer',
    gender: 'female',
    token_version: 0,
    permissions_mask: 0,
  },
};

export const driverRegisterRequestFixture: AuthRegisterDriverRequestDTO = {
  full_name: 'Ali Omar',
  birth_date: '1992-04-17',
  gender: 'male',
  email: 'ali.driver@example.com',
  primary_phone: '+218912345679',
  primary_phone_network: 'Madar',
  secondary_phone: '+218918888888',
  secondary_phone_network: 'Libyana',
  vehicle_type_id: 'veh_moto',
  vehicle_plate_number: '12345',
  vehicle_brand: 'Honda',
  vehicle_model: 'CB125',
  vehicle_color: 'white',
  password: 'StrongPassword#1',
  password_confirm: 'StrongPassword#1',
};

export const driverRegisterResponseFixture: AuthTokenPairDTO = {
  access_token: 'jwt-access',
  refresh_token: 'jwt-refresh',
  token_type: 'Bearer',
  expires_in: 3600,
  session: {
    user_id: 'usr_driver_01',
    role: 'driver',
    gender: 'male',
    token_version: 0,
    permissions_mask: 0,
  },
};
