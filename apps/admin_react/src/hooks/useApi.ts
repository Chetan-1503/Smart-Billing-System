import { useState, useEffect, useCallback } from 'react';
import { apiClient } from '../api/client';
import type { ApiResponse } from '../api/types';

interface UseApiResult<T> {
  data: T | null;
  count?: number;
  error: Error | null;
  isLoading: boolean;
  refetch: () => Promise<void>;
}

export function useApi<T>(endpoint: string | null): UseApiResult<T> {
  const [data, setData] = useState<T | null>(null);
  const [count, setCount] = useState<number | undefined>(undefined);
  const [error, setError] = useState<Error | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(!!endpoint);

  const fetchData = useCallback(async (showLoading = true) => {
    if (!endpoint) return;

    if (showLoading) {
      setIsLoading(true);
      setError(null);
    }
    try {
      const response: ApiResponse<T> = await apiClient.get<T>(endpoint);
      if (response.success) {
        setData(response.data);
        setCount(response.count);
      }
    } catch (err) {
      setError(err instanceof Error ? err : new Error('An unknown error occurred'));
    } finally {
      setIsLoading(false);
    }
  }, [endpoint]);

  useEffect(() => {
    // Initial load: `isLoading` already starts true, so skip the synchronous
    // loading toggle that would otherwise happen inside the effect.
    fetchData(false);
  }, [fetchData]);

  return { data, count, error, isLoading, refetch: fetchData };
}
