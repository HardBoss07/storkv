use crate::error::Result;
use crate::options::RetryPolicy;
use crate::transaction::Transaction;

use super::super::{StorkvPool, TxFuture};

impl StorkvPool {
    /// Run a transaction closure with the default retry policy.
    ///
    /// # Errors
    ///
    /// Returns the closure error when it is not retryable, or when the retry
    /// budget runs out.
    pub async fn transaction<F, T>(&self, body: F) -> Result<T>
    where
        F: for<'a> Fn(&'a mut Transaction) -> TxFuture<'a, T> + Send + Sync,
        T: Send,
    {
        self.transaction_with(self.inner.options.retry.clone(), body)
            .await
    }

    /// Run a transaction closure with an explicit retry policy.
    ///
    /// # Errors
    ///
    /// Returns the closure error when it is not retryable, or when the retry
    /// budget runs out.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the guard must outlive the retry loop iteration"
    )]
    pub async fn transaction_with<F, T>(&self, policy: RetryPolicy, body: F) -> Result<T>
    where
        F: for<'a> Fn(&'a mut Transaction) -> TxFuture<'a, T> + Send + Sync,
        T: Send,
    {
        let mut attempt = 0u32;
        loop {
            let connection = self.acquire().await?;
            let mut transaction = connection.begin().await?;
            match body(&mut transaction).await {
                Ok(value) => match transaction.commit().await {
                    Ok(()) => return Ok(value),
                    Err(error) if error.is_retryable() && attempt < policy.max_retries => {
                        tokio::time::sleep(policy.delay(attempt)).await;
                        attempt += 1;
                    }
                    Err(error) => return Err(error),
                },
                Err(error) => {
                    transaction.rollback().await;
                    if !error.is_retryable() || attempt >= policy.max_retries {
                        return Err(error);
                    }
                    tokio::time::sleep(policy.delay(attempt)).await;
                    attempt += 1;
                }
            }
        }
    }
}
