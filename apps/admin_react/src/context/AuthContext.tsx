import React, { createContext, useContext, useState, useEffect } from 'react';
import type { ReactNode } from 'react';
import { apiClient } from '../api/client';
import { live } from '../api/live';
import type { LoginRequest, TokenResponse } from '../api/types';

interface User {
  user_id: string;
  role: string;
}

interface AuthContextType {
  user: User | null;
  isAuthenticated: boolean;
  isLoading: boolean;
  login: (credentials: LoginRequest) => Promise<void>;
  logout: () => void;
}

const AuthContext = createContext<AuthContextType | undefined>(undefined);

export const AuthProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const [user, setUser] = useState<User | null>(null);
  const [isLoading, setIsLoading] = useState(true);

  useEffect(() => {
    const checkAuth = async () => {
      const token = localStorage.getItem('access_token');
      if (token) {
        try {
          const response = await apiClient.get<User>('/auth/me') as any;
          // Prefer the human-readable username; older tokens only carry a UUID subject.
          const displayName = response.username ?? response.user_id;
          if (displayName) {
            setUser({
              user_id: displayName,
              role: (response.role ?? '').toUpperCase(),
            });
          }
        } catch (error) {
          console.error("Auth check failed", error);
          localStorage.removeItem('access_token');
          localStorage.removeItem('refresh_token');
        }
      }
      setIsLoading(false);
    };

    checkAuth();
  }, []);

  useEffect(() => {
    if (!user) return;
    live.start();
    return () => live.stop();
  }, [user]);

  const login = async (credentials: LoginRequest) => {
    const response = await apiClient.post<TokenResponse>('/auth/login', credentials) as any;
    if (response.access_token) {
      localStorage.setItem('access_token', response.access_token);
      localStorage.setItem('refresh_token', response.refresh_token);
      setUser({
        user_id: response.username,
        role: (response.role ?? '').toUpperCase(),
      });
    }
  };

  const logout = () => {
    // Ends the session on the server too, so a copied token stops working.
    apiClient.post('/auth/logout', { refresh_token: localStorage.getItem('refresh_token') }).catch(console.error);
    localStorage.removeItem('access_token');
    localStorage.removeItem('refresh_token');
    setUser(null);
  };

  return (
    <AuthContext.Provider value={{ user, isAuthenticated: !!user, isLoading, login, logout }}>
      {children}
    </AuthContext.Provider>
  );
};

export const useAuth = () => {
  const context = useContext(AuthContext);
  if (context === undefined) {
    throw new Error('useAuth must be used within an AuthProvider');
  }
  return context;
};
