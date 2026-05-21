import Foundation
import HealthKit

final class AppleHealthBridge {
    private let healthStore = HKHealthStore()
    private let calendar = Calendar.current
    private let dateFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = .current
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter
    }()

    func requestAuthorization(for groups: Set<SampleGroup>) async throws {
        guard HKHealthStore.isHealthDataAvailable() else {
            throw BridgeError.healthUnavailable
        }

        let readTypes = healthTypes(for: groups)
        try await withCheckedThrowingContinuation { continuation in
            healthStore.requestAuthorization(toShare: Set<HKSampleType>(), read: readTypes) { success, error in
                if let error {
                    continuation.resume(throwing: error)
                    return
                }
                if success {
                    continuation.resume(returning: ())
                } else {
                    continuation.resume(throwing: BridgeError.invalidPairing("Apple Health authorization was not granted."))
                }
            }
        }
    }

    func readSamples(days: Int, groups: Set<SampleGroup>) async throws -> [BridgeHealthSample] {
        guard HKHealthStore.isHealthDataAvailable() else {
            throw BridgeError.healthUnavailable
        }

        let range = dateRange(days: days)
        var samples: [BridgeHealthSample] = []

        if groups.contains(.steps) {
            samples.append(contentsOf: try await dailyCumulativeSamples(
                identifier: .stepCount,
                kind: "steps",
                unit: "count",
                healthUnit: .count(),
                start: range.start,
                end: range.end
            ))
        }

        if groups.contains(.activeCalories) {
            samples.append(contentsOf: try await dailyCumulativeSamples(
                identifier: .activeEnergyBurned,
                kind: "calories_burned",
                unit: "kcal",
                healthUnit: .kilocalorie(),
                start: range.start,
                end: range.end
            ))
        }

        if groups.contains(.workouts) {
            samples.append(contentsOf: try await workoutSamples(start: range.start, end: range.end))
        }

        if groups.contains(.sleep) {
            samples.append(contentsOf: try await sleepSamples(start: range.start, end: range.end))
        }

        if groups.contains(.weight) {
            samples.append(contentsOf: try await quantitySamples(
                identifier: .bodyMass,
                kind: "weight",
                unit: "kg",
                healthUnit: .gramUnit(with: .kilo),
                start: range.start,
                end: range.end
            ))
        }

        if groups.contains(.bodyFat) {
            samples.append(contentsOf: try await quantitySamples(
                identifier: .bodyFatPercentage,
                kind: "body_fat_percent",
                unit: "%",
                healthUnit: .percent(),
                start: range.start,
                end: range.end,
                transform: { rawValue in
                    rawValue <= 1.0 ? rawValue * 100.0 : rawValue
                }
            ))
        }

        return samples
            .filter { $0.value > 0 }
            .sorted { $0.recordedAt < $1.recordedAt }
    }

    private func healthTypes(for groups: Set<SampleGroup>) -> Set<HKObjectType> {
        var types = Set<HKObjectType>()

        if groups.contains(.steps), let type = HKQuantityType.quantityType(forIdentifier: .stepCount) {
            types.insert(type)
        }
        if groups.contains(.activeCalories), let type = HKQuantityType.quantityType(forIdentifier: .activeEnergyBurned) {
            types.insert(type)
        }
        if groups.contains(.workouts) {
            types.insert(HKObjectType.workoutType())
        }
        if groups.contains(.sleep), let type = HKObjectType.categoryType(forIdentifier: .sleepAnalysis) {
            types.insert(type)
        }
        if groups.contains(.weight), let type = HKQuantityType.quantityType(forIdentifier: .bodyMass) {
            types.insert(type)
        }
        if groups.contains(.bodyFat), let type = HKQuantityType.quantityType(forIdentifier: .bodyFatPercentage) {
            types.insert(type)
        }

        return types
    }

    private func dailyCumulativeSamples(
        identifier: HKQuantityTypeIdentifier,
        kind: String,
        unit: String,
        healthUnit: HKUnit,
        start: Date,
        end: Date
    ) async throws -> [BridgeHealthSample] {
        guard let quantityType = HKQuantityType.quantityType(forIdentifier: identifier) else {
            return []
        }

        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [.strictStartDate])
        var interval = DateComponents()
        interval.day = 1
        let anchorDate = calendar.startOfDay(for: start)

        return try await withCheckedThrowingContinuation { continuation in
            let query = HKStatisticsCollectionQuery(
                quantityType: quantityType,
                quantitySamplePredicate: predicate,
                options: .cumulativeSum,
                anchorDate: anchorDate,
                intervalComponents: interval
            )
            query.initialResultsHandler = { [weak self] _, results, error in
                guard let self else {
                    continuation.resume(returning: [])
                    return
                }
                if let error {
                    continuation.resume(throwing: error)
                    return
                }
                guard let results else {
                    continuation.resume(returning: [])
                    return
                }

                var samples: [BridgeHealthSample] = []
                results.enumerateStatistics(from: start, to: end) { statistic, _ in
                    guard let quantity = statistic.sumQuantity() else {
                        return
                    }
                    let value = quantity.doubleValue(for: healthUnit)
                    guard value > 0 else {
                        return
                    }
                    let date = statistic.startDate
                    samples.append(BridgeHealthSample(
                        kind: kind,
                        value: value,
                        unit: unit,
                        recordedAt: date,
                        sourceSampleID: "apple_health:\(kind):\(self.dateFormatter.string(from: date))",
                        metadata: self.metadata(readMode: "daily_aggregate")
                    ))
                }
                continuation.resume(returning: samples)
            }
            healthStore.execute(query)
        }
    }

    private func quantitySamples(
        identifier: HKQuantityTypeIdentifier,
        kind: String,
        unit: String,
        healthUnit: HKUnit,
        start: Date,
        end: Date,
        transform: @escaping (Double) -> Double = { $0 }
    ) async throws -> [BridgeHealthSample] {
        guard let quantityType = HKQuantityType.quantityType(forIdentifier: identifier) else {
            return []
        }

        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [.strictStartDate])
        let sort = NSSortDescriptor(key: HKSampleSortIdentifierStartDate, ascending: true)

        return try await withCheckedThrowingContinuation { continuation in
            let query = HKSampleQuery(
                sampleType: quantityType,
                predicate: predicate,
                limit: HKObjectQueryNoLimit,
                sortDescriptors: [sort]
            ) { [weak self] _, results, error in
                guard let self else {
                    continuation.resume(returning: [])
                    return
                }
                if let error {
                    continuation.resume(throwing: error)
                    return
                }

                let samples = (results as? [HKQuantitySample] ?? []).compactMap { sample -> BridgeHealthSample? in
                    let value = transform(sample.quantity.doubleValue(for: healthUnit))
                    guard value > 0 else {
                        return nil
                    }
                    return BridgeHealthSample(
                        kind: kind,
                        value: value,
                        unit: unit,
                        recordedAt: sample.startDate,
                        sourceSampleID: "apple_health:\(kind):\(sample.uuid.uuidString)",
                        metadata: self.metadata(readMode: "quantity_sample")
                    )
                }
                continuation.resume(returning: samples)
            }
            healthStore.execute(query)
        }
    }

    private func workoutSamples(start: Date, end: Date) async throws -> [BridgeHealthSample] {
        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [.strictStartDate])
        let sort = NSSortDescriptor(key: HKSampleSortIdentifierStartDate, ascending: true)

        return try await withCheckedThrowingContinuation { continuation in
            let query = HKSampleQuery(
                sampleType: HKObjectType.workoutType(),
                predicate: predicate,
                limit: HKObjectQueryNoLimit,
                sortDescriptors: [sort]
            ) { [weak self] _, results, error in
                guard let self else {
                    continuation.resume(returning: [])
                    return
                }
                if let error {
                    continuation.resume(throwing: error)
                    return
                }

                let samples = (results as? [HKWorkout] ?? []).compactMap { workout -> BridgeHealthSample? in
                    let minutes = workout.duration / 60.0
                    guard minutes > 0 else {
                        return nil
                    }
                    var metadata = self.metadata(readMode: "workout")
                    metadata["activity_type"] = String(workout.workoutActivityType.rawValue)
                    metadata["activity_label"] = self.activityLabel(workout.workoutActivityType)
                    return BridgeHealthSample(
                        kind: "workout_minutes",
                        value: minutes,
                        unit: "min",
                        recordedAt: workout.startDate,
                        sourceSampleID: "apple_health:workout_minutes:\(workout.uuid.uuidString)",
                        metadata: metadata
                    )
                }
                continuation.resume(returning: samples)
            }
            healthStore.execute(query)
        }
    }

    private func sleepSamples(start: Date, end: Date) async throws -> [BridgeHealthSample] {
        guard let sleepType = HKObjectType.categoryType(forIdentifier: .sleepAnalysis) else {
            return []
        }

        let predicate = HKQuery.predicateForSamples(withStart: start, end: end, options: [.strictStartDate])
        let sort = NSSortDescriptor(key: HKSampleSortIdentifierStartDate, ascending: true)

        return try await withCheckedThrowingContinuation { continuation in
            let query = HKSampleQuery(
                sampleType: sleepType,
                predicate: predicate,
                limit: HKObjectQueryNoLimit,
                sortDescriptors: [sort]
            ) { [weak self] _, results, error in
                guard let self else {
                    continuation.resume(returning: [])
                    return
                }
                if let error {
                    continuation.resume(throwing: error)
                    return
                }

                var dailyMinutes: [Date: Double] = [:]
                (results as? [HKCategorySample] ?? []).forEach { sample in
                    guard self.isAsleepStage(sample.value) else {
                        return
                    }
                    let minutes = sample.endDate.timeIntervalSince(sample.startDate) / 60.0
                    guard minutes > 0 else {
                        return
                    }
                    let day = self.calendar.startOfDay(for: sample.startDate)
                    dailyMinutes[day, default: 0.0] += minutes
                }

                let samples = dailyMinutes
                    .sorted { $0.key < $1.key }
                    .map { day, minutes in
                        BridgeHealthSample(
                            kind: "sleep_minutes",
                            value: minutes,
                            unit: "min",
                            recordedAt: day,
                            sourceSampleID: "apple_health:sleep_minutes:\(self.dateFormatter.string(from: day))",
                            metadata: self.metadata(readMode: "daily_sleep_aggregate")
                        )
                    }
                continuation.resume(returning: samples)
            }
            healthStore.execute(query)
        }
    }

    private func dateRange(days: Int) -> (start: Date, end: Date) {
        let safeDays = max(days, 1)
        let todayStart = calendar.startOfDay(for: Date())
        let start = calendar.date(byAdding: .day, value: -(safeDays - 1), to: todayStart) ?? todayStart
        let end = calendar.date(byAdding: .day, value: 1, to: todayStart) ?? Date()
        return (start, end)
    }

    private func metadata(readMode: String) -> [String: String] {
        [
            "bridge": "ios_apple_health",
            "sdk": "healthkit",
            "read_mode": readMode
        ]
    }

    private func isAsleepStage(_ rawValue: Int) -> Bool {
        guard let value = HKCategoryValueSleepAnalysis(rawValue: rawValue) else {
            return false
        }
        switch value {
        case .asleepUnspecified, .asleepCore, .asleepDeep, .asleepREM:
            return true
        default:
            return false
        }
    }

    private func activityLabel(_ activityType: HKWorkoutActivityType) -> String {
        switch activityType {
        case .walking:
            return "Walking"
        case .running:
            return "Running"
        case .cycling:
            return "Cycling"
        case .hiking:
            return "Hiking"
        case .swimming:
            return "Swimming"
        case .yoga:
            return "Yoga"
        case .traditionalStrengthTraining:
            return "Strength training"
        case .functionalStrengthTraining:
            return "Functional training"
        case .highIntensityIntervalTraining:
            return "HIIT"
        case .elliptical:
            return "Elliptical"
        case .rowing:
            return "Rowing"
        case .stairClimbing:
            return "Stair climbing"
        case .coreTraining:
            return "Core training"
        case .mixedCardio:
            return "Mixed cardio"
        case .dance:
            return "Dance"
        case .other:
            return "Workout"
        @unknown default:
            return "Workout"
        }
    }
}
