# The PHP oracle: the PHP version the recorded vectors come from. Recording
# and comparison only; never deployed.
FROM php:8.4.27-cli-bookworm

# phpcr-utils compares decimals with bccomp() when the extension is there.
RUN docker-php-ext-install bcmath

# psr/log for the logger and PHPUnit for the stubs of the interfaces.
COPY --from=composer:2 /usr/bin/composer /usr/bin/composer
RUN apt-get update \
    && apt-get install -y --no-install-recommends unzip \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir /opt/oracle && cd /opt/oracle \
    && composer require --no-interaction --no-progress \
        psr/log:^3 phpunit/phpunit:^11.5

# /work is this repository (read-only); recorders load the packages
# from /work/upstream (scripts/fetch-upstream.sh).
WORKDIR /work
ENTRYPOINT ["php", "-d", "display_errors=stderr"]
